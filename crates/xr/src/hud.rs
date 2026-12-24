//! What the wearer sees inside the headset while recording: a status
//! panel that floats ahead of them, and a wrist menu over a palm turned
//! toward their face. Plain pictures and geometry, so it's testable
//! without a headset; `openxr` shows them as quad layers.
//!
//! The panel follows the head lazily: it stays put while the wearer looks
//! around and drifts back in front once they turn well away. The wrist menu
//! sits just over the palm, facing the eyes; the other hand's index
//! fingertip presses its buttons ([`controls`](crate::controls)).

use std::sync::Arc;

use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use glam::{Mat3, Quat, Vec2, Vec3};

use crate::frame::{Hand, HandJoint, Pose};

/// A picture for a layer: `width × height` pixels, RGBA, sRGB colours with
/// straight (not premultiplied) alpha, the top row first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Image {
    fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; (width * height * 4) as usize],
        }
    }
}

/// A picture shown on the panel (the character as the editor draws it).
/// Pictures compare by which picture they are, not pixel by pixel.
#[derive(Clone, Debug)]
pub struct Picture(pub Arc<Image>);

impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// One hand's grip lock, as the panel shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct LockLamp {
    /// "Left hand".
    pub hand: String,
    pub locked: bool,
    /// A pinch is locking (or unlocking) it: how far, 0 to 1.
    pub changing: Option<f32>,
}

/// How the panel's headline reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Normal,
    /// Recording: red.
    Recording,
    /// Something needs doing: amber.
    Warning,
    /// Done (saved, calibrated): green.
    Done,
}

/// How a tracked part shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Light {
    /// Seen: green.
    Seen,
    /// Reported but only guessed (out of view): amber.
    Guessed,
    /// Not there: grey.
    #[default]
    Off,
}

/// What the status panel shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PanelView {
    /// The headline: "Ready", "Recording 0:12", "Saved Take 3".
    pub title: String,
    pub tone: Tone,
    /// A big number in the middle, for a countdown.
    pub big: Option<String>,
    /// A line under the headline.
    pub detail: String,
    /// Tracked parts, each with its light.
    pub lights: Vec<(String, Light)>,
    /// Each hand's grip lock.
    pub locks: Vec<LockLamp>,
    /// Settings that are on, such as "Mirror".
    pub flags: Vec<String>,
    /// How to work it from here, a line each.
    pub hints: Vec<String>,
    /// The character from the front as lines, both ends in 0..1 (x to the
    /// right, y up): shown when there's no [`body`](Self::body) picture.
    pub figure: Vec<[Vec2; 2]>,
    /// The character's hands seen from its eyes, [`HANDS_PICTURE`] pixels.
    pub hands: Option<Picture>,
    /// The character's whole body from the front, as in a mirror,
    /// [`BODY_PICTURE`] pixels.
    pub body: Option<Picture>,
}

/// One wrist-menu button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuButton {
    pub label: String,
    /// Shown lit: a setting that's on (Mirror, a locked grip).
    pub on: bool,
}

/// What the wrist menu shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuView {
    pub buttons: Vec<MenuButton>,
    /// The button under the fingertip.
    pub hovered: Option<usize>,
    /// How far the hovered button is to pressing, 0 to 1.
    pub progress: f32,
}

/// The panel's picture size, pixels.
pub const PANEL_PIXELS: [u32; 2] = [1400, 640];
/// The panel's size in the headset, metres (about 2,130 pixels a metre).
pub const PANEL_SIZE: Vec2 = Vec2::new(0.656, 0.30);
/// The text's width on the panel, pixels: the pictures are to its right.
const TEXT_WIDTH: f32 = 600.0;
/// The size of the panel's picture of the hands, pixels.
pub const HANDS_PICTURE: [u32; 2] = [480, 600];
/// The size of the panel's picture of the whole body, pixels.
pub const BODY_PICTURE: [u32; 2] = [280, 600];
/// A lock badge's picture size, pixels.
pub const BADGE_PIXELS: [u32; 2] = [160, 160];
/// A lock badge's size in the headset, metres.
pub const BADGE_SIZE: Vec2 = Vec2::new(0.045, 0.045);
/// How far above the palm a lock badge floats, metres.
const BADGE_OVER_HAND: f32 = 0.09;
/// The wrist menu's picture size, pixels.
pub const MENU_PIXELS: [u32; 2] = [512, 384];
/// The wrist menu's size in the headset, metres.
pub const MENU_SIZE: Vec2 = Vec2::new(0.16, 0.12);
/// The wrist menu's buttons, across.
pub const MENU_COLUMNS: usize = 2;

/// How far ahead of the eyes the panel floats, and how far below them.
const PANEL_AHEAD: f32 = 0.85;
const PANEL_BELOW: f32 = 0.22;
/// The panel drifts back in front once the head turns this far from it.
const PANEL_TURN: f32 = 35.0;
/// Of the way left, how much the panel moves a frame while drifting back.
const PANEL_EASE: f32 = 0.08;

/// The palm must face the eyes this squarely (cosine) for its menu.
pub const PALM_FACING: f32 = 0.6;
/// How far over the palm the wrist menu floats, metres.
const MENU_OVER_PALM: f32 = 0.06;

const BACKGROUND: [u8; 4] = [20, 22, 26, 225];
const BUTTON: [u8; 4] = [48, 52, 60, 255];
const BUTTON_ON: [u8; 4] = [40, 96, 160, 255];
const BUTTON_HOVER: [u8; 4] = [72, 78, 90, 255];
const TEXT: [u8; 4] = [236, 238, 242, 255];
const WEAK: [u8; 4] = [160, 166, 176, 255];
const RED: [u8; 4] = [232, 64, 64, 255];
const AMBER: [u8; 4] = [236, 172, 48, 255];
const GREEN: [u8; 4] = [80, 200, 110, 255];
const GREY: [u8; 4] = [96, 100, 108, 255];
const FIGURE: [u8; 4] = [130, 190, 255, 255];
const LOCKED: [u8; 4] = [90, 170, 255, 255];
const SLOT: [u8; 4] = [34, 37, 43, 255];

fn font() -> FontRef<'static> {
    // Inter (SIL Open Font License), the editor's own font.
    FontRef::try_from_slice(include_bytes!("../../../assets/fonts/Inter-Medium.ttf"))
        .expect("Inter is a valid font")
}

/// The status panel's picture: text on the left, the character on the
/// right (its hands from its eyes and its body as in a mirror, or the
/// line figure until those are drawn).
pub fn draw_panel(view: &PanelView) -> Image {
    let mut canvas = Canvas::new(PANEL_PIXELS[0], PANEL_PIXELS[1]);
    let (w, h) = (canvas.width(), canvas.height());
    canvas.rounded_rect(0.0, 0.0, w, h, 28.0, BACKGROUND);
    let right = TEXT_WIDTH - 20.0;
    let tone = match view.tone {
        Tone::Normal => TEXT,
        Tone::Recording => RED,
        Tone::Warning => AMBER,
        Tone::Done => GREEN,
    };
    let mut x = 40.0;
    if view.tone == Tone::Recording {
        canvas.circle(58.0, 70.0, 16.0, RED);
        x = 90.0;
    }
    canvas.text(x, 92.0, 56.0, &view.title, tone, right - x);
    canvas.text(40.0, 148.0, 30.0, &view.detail, WEAK, right - 40.0);

    // The tracked parts, a light each.
    let mut x = 40.0;
    let mut y = 210.0;
    for (name, light) in &view.lights {
        let colour = match light {
            Light::Seen => GREEN,
            Light::Guessed => AMBER,
            Light::Off => GREY,
        };
        let width = canvas.measure(28.0, name) + 62.0;
        if x + width > right && x > 40.0 {
            x = 40.0;
            y += 42.0;
        }
        canvas.circle(x + 11.0, y - 9.0, 10.0, colour);
        canvas.text(x + 30.0, y, 28.0, name, TEXT, width);
        x += width;
    }

    // Each hand's grip lock: a padlock, and a filling bar while a pinch
    // is locking or unlocking it.
    for lock in &view.locks {
        y += 56.0;
        let (words, colour) = match (lock.changing, lock.locked) {
            (Some(_), false) => (format!("Locking {}…", lower(&lock.hand)), AMBER),
            (Some(_), true) => (format!("Unlocking {}…", lower(&lock.hand)), AMBER),
            (None, true) => (format!("{} locked", lock.hand), LOCKED),
            (None, false) => (format!("{} free", lock.hand), WEAK),
        };
        canvas.padlock(58.0, y - 12.0, 34.0, lock.locked, colour);
        canvas.text(92.0, y, 30.0, &words, colour, right - 92.0);
        if let Some(progress) = lock.changing {
            let width = right - 92.0;
            canvas.rounded_rect(92.0, y + 10.0, width, 8.0, 4.0, GREY);
            canvas.rounded_rect(
                92.0,
                y + 10.0,
                width * progress.clamp(0.0, 1.0),
                8.0,
                4.0,
                AMBER,
            );
        }
    }
    if !view.flags.is_empty() {
        y += 52.0;
        canvas.text(
            40.0,
            y,
            28.0,
            &view.flags.join("  ·  "),
            [140, 196, 255, 255],
            right - 40.0,
        );
    }

    // How to work it, at the bottom, wrapped to the text's width.
    let lines: Vec<String> = view
        .hints
        .iter()
        .flat_map(|hint| canvas.wrap(24.0, hint, right - 40.0))
        .collect();
    let mut y = h - 28.0 - 32.0 * lines.len().saturating_sub(1) as f32;
    for line in &lines {
        canvas.text(40.0, y, 24.0, line, WEAK, right - 40.0);
        y += 32.0;
    }

    // The character, on the right.
    let [hw, hh] = HANDS_PICTURE.map(|n| n as f32);
    let [bw, bh] = BODY_PICTURE.map(|n| n as f32);
    let (hands_x, body_x, top) = (TEXT_WIDTH + 10.0, TEXT_WIDTH + hw + 20.0, 20.0);
    match &view.hands {
        Some(Picture(image)) => canvas.picture(hands_x, top, image, 18.0),
        None => {
            canvas.rounded_rect(hands_x, top, hw, hh, 18.0, SLOT);
            canvas.text(
                hands_x + 24.0,
                top + hh / 2.0,
                26.0,
                "Hands from its eyes",
                GREY,
                hw - 48.0,
            );
        }
    }
    match &view.body {
        Some(Picture(image)) => canvas.picture(body_x, top, image, 18.0),
        None => {
            canvas.rounded_rect(body_x, top, bw, bh, 18.0, SLOT);
            let box_min = Vec2::new(body_x + 20.0, top + 20.0);
            let box_size = Vec2::new(bw - 40.0, bh - 40.0);
            for [a, b] in &view.figure {
                let at = |p: Vec2| box_min + Vec2::new(p.x, 1.0 - p.y) * box_size;
                canvas.line(at(*a), at(*b), 5.0, FIGURE);
            }
        }
    }
    for (x, label) in [(hands_x, "Hands"), (body_x, "Mirror")] {
        let width = canvas.measure(22.0, label) + 20.0;
        canvas.rounded_rect(x + 10.0, top + 10.0, width, 32.0, 10.0, [0, 0, 0, 150]);
        canvas.text(x + 20.0, top + 34.0, 22.0, label, TEXT, width);
    }

    if let Some(big) = &view.big {
        let size = 220.0;
        let width = canvas.measure(size, big);
        canvas.circle(w / 2.0, h / 2.0, 150.0, [0, 0, 0, 170]);
        canvas.text((w - width) / 2.0, h / 2.0 + 80.0, size, big, TEXT, w);
    }
    canvas.image
}

/// `hand` ("Left hand") in a sentence.
fn lower(hand: &str) -> String {
    hand.to_lowercase()
}

/// A caption's picture: `text` in one line on a dark rounded card,
/// `width × height` pixels, cut short with "…" if it doesn't fit. For a
/// hint shown beside a hand (`vr-play`'s guides).
pub fn draw_caption(text: &str, width: u32, height: u32) -> Image {
    let mut canvas = Canvas::new(width.max(8), height.max(8));
    let (w, h) = (canvas.width(), canvas.height());
    canvas.rounded_rect(0.0, 0.0, w, h, h * 0.5, BACKGROUND);
    let size = h * 0.48;
    let room = w - h;
    let wide = canvas.measure(size, text).min(room);
    canvas.text(
        (w - wide) * 0.5,
        h * 0.5 + size * 0.36,
        size,
        text,
        TEXT,
        room,
    );
    canvas.image
}

/// A lock badge's picture: a padlock, shut and ringed when the hand is
/// locked, with a ring filling round it while a pinch is locking (or
/// unlocking) it.
pub fn draw_badge(locked: bool, changing: Option<f32>) -> Image {
    let mut canvas = Canvas::new(BADGE_PIXELS[0], BADGE_PIXELS[1]);
    let (cx, cy) = (canvas.width() / 2.0, canvas.height() / 2.0);
    canvas.circle(cx, cy, 72.0, BACKGROUND);
    let colour = match (changing, locked) {
        (Some(_), _) => AMBER,
        (None, true) => LOCKED,
        (None, false) => WEAK,
    };
    canvas.padlock(cx, cy + 4.0, 70.0, locked, colour);
    match changing {
        Some(progress) => {
            canvas.arc(cx, cy, 66.0, 10.0, 1.0, GREY);
            canvas.arc(cx, cy, 66.0, 10.0, progress.clamp(0.0, 1.0), AMBER);
        }
        None if locked => canvas.arc(cx, cy, 66.0, 10.0, 1.0, LOCKED),
        None => {}
    }
    canvas.image
}

/// Where a lock badge floats for `hand`: above the palm, facing the eyes.
pub fn badge_pose(hand: &Hand, head: &Pose) -> Pose {
    let palm = hand.joint(HandJoint::Palm).position;
    let position = palm + Vec3::Y * BADGE_OVER_HAND;
    Pose::new(position, facing(position, head.position))
}

/// The wrist menu's picture.
pub fn draw_menu(view: &MenuView) -> Image {
    let mut canvas = Canvas::new(MENU_PIXELS[0], MENU_PIXELS[1]);
    let (w, h) = (canvas.width(), canvas.height());
    canvas.rounded_rect(0.0, 0.0, w, h, 24.0, BACKGROUND);
    for (i, button) in view.buttons.iter().enumerate() {
        let [x0, y0, x1, y1] = menu_cell(i, view.buttons.len()).to_array();
        let (x0, y0, x1, y1) = (x0 * w + 8.0, y0 * h + 8.0, x1 * w - 8.0, y1 * h - 8.0);
        let hovered = view.hovered == Some(i);
        let fill = match (button.on, hovered) {
            (_, true) => BUTTON_HOVER,
            (true, false) => BUTTON_ON,
            (false, false) => BUTTON,
        };
        canvas.rounded_rect(x0, y0, x1 - x0, y1 - y0, 18.0, fill);
        if hovered && view.progress > 0.0 {
            let filled = (x1 - x0) * view.progress.clamp(0.0, 1.0);
            canvas.rounded_rect(x0, y1 - 12.0, filled, 12.0, 6.0, GREEN);
        }
        let size = 34.0;
        let width = canvas.measure(size, &button.label).min(x1 - x0 - 16.0);
        let x = (x0 + x1 - width) / 2.0;
        canvas.text(
            x,
            (y0 + y1) / 2.0 + size * 0.35,
            size,
            &button.label,
            TEXT,
            x1 - x - 8.0,
        );
    }
    canvas.image
}

/// Button `index` of `count`'s cell on the menu, in 0..1 across and down:
/// `[left, top, right, bottom]`. One button fills the menu; more go in
/// [`MENU_COLUMNS`] columns.
fn menu_cell(index: usize, count: usize) -> glam::Vec4 {
    let columns = if count <= 1 { 1 } else { MENU_COLUMNS };
    let rows = count.div_ceil(columns).max(1);
    let (column, row) = (index % columns, index / columns);
    let (cw, rh) = (1.0 / columns as f32, 1.0 / rows as f32);
    glam::Vec4::new(
        column as f32 * cw,
        row as f32 * rh,
        (column + 1) as f32 * cw,
        (row + 1) as f32 * rh,
    )
}

/// The button of `count` at `local` (metres on the menu from its middle,
/// +x right, +y up), if any.
pub fn menu_button_at(local: Vec2, count: usize) -> Option<usize> {
    let across = local.x / MENU_SIZE.x + 0.5;
    let down = 0.5 - local.y / MENU_SIZE.y;
    (0..count).find(|&i| {
        let [x0, y0, x1, y1] = menu_cell(i, count).to_array();
        (x0..x1).contains(&across) && (y0..y1).contains(&down)
    })
}

/// The turn that faces a layer at `position` toward `eye`, upright.
fn facing(position: Vec3, eye: Vec3) -> Quat {
    let z = (eye - position).try_normalize().unwrap_or(Vec3::Z);
    let x = Vec3::Y.cross(z).try_normalize().unwrap_or(Vec3::X);
    let y = z.cross(x);
    Quat::from_mat3(&Mat3::from_cols(x, y, z)).normalize()
}

/// How squarely `hand`'s palm faces `head`: 1 straight at the eyes, below
/// 0 turned away.
pub fn palm_toward(hand: &Hand, head: &Pose) -> f32 {
    let palm = hand.joint(HandJoint::Palm);
    // +Y is out of the back of the hand, so the palm faces -Y.
    let out = palm.orientation * Vec3::NEG_Y;
    let to_eyes = (head.position - palm.position).normalize_or_zero();
    out.dot(to_eyes)
}

/// Where the wrist menu floats for `hand`: just over the palm, facing the
/// eyes.
pub fn menu_pose(hand: &Hand, head: &Pose) -> Pose {
    let palm = hand.joint(HandJoint::Palm);
    let out = palm.orientation * Vec3::NEG_Y;
    let position = palm.position + out * MENU_OVER_PALM;
    Pose::new(position, facing(position, head.position))
}

/// `point` on the menu at `menu`: metres across it from its middle (+x
/// right, +y up), and how far in front of it (toward the eyes).
pub fn on_menu(menu: &Pose, point: Vec3) -> (Vec2, f32) {
    let local = menu.orientation.inverse() * (point - menu.position);
    (local.truncate(), local.z)
}

/// Keeps the panel ahead of the wearer, lazily.
#[derive(Clone, Copy, Debug, Default)]
pub struct PanelFollow {
    pose: Option<Pose>,
    /// Drifting back in front.
    moving: bool,
}

impl PanelFollow {
    /// Where the panel is for `head` (tracking space), moved on a frame.
    pub fn update(&mut self, head: &Pose) -> Pose {
        let ahead = flat(head.orientation * Vec3::NEG_Z).unwrap_or(Vec3::NEG_Z);
        let target_at = head.position + ahead * PANEL_AHEAD - Vec3::Y * PANEL_BELOW;
        let Some(pose) = self.pose else {
            let pose = Pose::new(target_at, facing(target_at, head.position));
            self.pose = Some(pose);
            return pose;
        };
        let now_dir = flat(pose.position - head.position).unwrap_or(ahead);
        let turned = now_dir.dot(ahead).clamp(-1.0, 1.0).acos().to_degrees();
        let off = (pose.position - target_at).length();
        if turned > PANEL_TURN || off > 0.5 {
            self.moving = true;
        }
        let mut position = pose.position;
        if self.moving {
            position = position.lerp(target_at, PANEL_EASE);
            if position.distance(target_at) < 0.01 {
                self.moving = false;
            }
        }
        let pose = Pose::new(position, facing(position, head.position));
        self.pose = Some(pose);
        pose
    }
}

fn flat(direction: Vec3) -> Option<Vec3> {
    Vec3::new(direction.x, 0.0, direction.z).try_normalize()
}

/// A picture being drawn: filled shapes and text, blended over.
struct Canvas {
    image: Image,
    font: FontRef<'static>,
}

impl Canvas {
    fn new(width: u32, height: u32) -> Self {
        Self {
            image: Image::new(width, height),
            font: font(),
        }
    }

    fn width(&self) -> f32 {
        self.image.width as f32
    }

    fn height(&self) -> f32 {
        self.image.height as f32
    }

    /// Blends `colour` over pixel (`x`, `y`) at `cover` (0 to 1).
    fn blend(&mut self, x: i64, y: i64, colour: [u8; 4], cover: f32) {
        if x < 0 || y < 0 || x >= self.image.width as i64 || y >= self.image.height as i64 {
            return;
        }
        let a = cover.clamp(0.0, 1.0) * colour[3] as f32 / 255.0;
        if a <= 0.0 {
            return;
        }
        let i = ((y as u32 * self.image.width + x as u32) * 4) as usize;
        let px = &mut self.image.pixels[i..i + 4];
        let under = px[3] as f32 / 255.0;
        let out = a + under * (1.0 - a);
        for c in 0..3 {
            let mixed = (colour[c] as f32 * a + px[c] as f32 * under * (1.0 - a)) / out;
            px[c] = mixed.round().clamp(0.0, 255.0) as u8;
        }
        px[3] = (out * 255.0).round() as u8;
    }

    /// Fills pixels by how much of each `inside` covers (2×2 samples).
    fn fill(&mut self, bounds: [f32; 4], colour: [u8; 4], inside: impl Fn(f32, f32) -> bool) {
        let [x0, y0, x1, y1] = bounds;
        for y in (y0.floor() as i64)..(y1.ceil() as i64) {
            for x in (x0.floor() as i64)..(x1.ceil() as i64) {
                let mut cover = 0.0;
                for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                    if inside(x as f32 + dx, y as f32 + dy) {
                        cover += 0.25;
                    }
                }
                if cover > 0.0 {
                    self.blend(x, y, colour, cover);
                }
            }
        }
    }

    fn rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, colour: [u8; 4]) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let r = r.min(w / 2.0).min(h / 2.0);
        // Not `clamp`: a rectangle exactly 2r across can have its lower
        // bound a rounding error above its upper one, and `clamp` panics.
        self.fill([x, y, x + w, y + h], colour, |px, py| {
            let cx = px.max(x + r).min(x + w - r);
            let cy = py.max(y + r).min(y + h - r);
            (px - cx).powi(2) + (py - cy).powi(2) <= r * r
        });
    }

    fn circle(&mut self, cx: f32, cy: f32, r: f32, colour: [u8; 4]) {
        self.fill([cx - r, cy - r, cx + r, cy + r], colour, |px, py| {
            (px - cx).powi(2) + (py - cy).powi(2) <= r * r
        });
    }

    fn line(&mut self, a: Vec2, b: Vec2, width: f32, colour: [u8; 4]) {
        let half = width / 2.0;
        let min = a.min(b) - half;
        let max = a.max(b) + half;
        let along = b - a;
        let length = along.length_squared().max(1e-6);
        self.fill([min.x, min.y, max.x, max.y], colour, |px, py| {
            let p = Vec2::new(px, py);
            let t = ((p - a).dot(along) / length).clamp(0.0, 1.0);
            p.distance(a + along * t) <= half
        });
    }

    /// Draws `image` with its top left at (`x`, `y`), corners rounded by
    /// `r`.
    fn picture(&mut self, x: f32, y: f32, image: &Image, r: f32) {
        let (w, h) = (image.width as f32, image.height as f32);
        let r = r.min(w / 2.0).min(h / 2.0);
        let inside = |px: f32, py: f32| {
            let cx = px.max(r).min(w - r);
            let cy = py.max(r).min(h - r);
            (px - cx).powi(2) + (py - cy).powi(2) <= r * r
        };
        let (x0, y0) = (x.round() as i64, y.round() as i64);
        for py in 0..image.height {
            for px in 0..image.width {
                let (fx, fy) = (px as f32, py as f32);
                let near_corner = (fx < r || fx > w - r - 1.0) && (fy < r || fy > h - r - 1.0);
                let cover = if near_corner {
                    [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)]
                        .iter()
                        .filter(|(dx, dy)| inside(fx + dx, fy + dy))
                        .count() as f32
                        / 4.0
                } else {
                    1.0
                };
                let i = ((py * image.width + px) * 4) as usize;
                let mut colour = [0; 4];
                colour.copy_from_slice(&image.pixels[i..i + 4]);
                self.blend(x0 + px as i64, y0 + py as i64, colour, cover);
            }
        }
    }

    /// Part of a ring round (`cx`, `cy`): `fraction` of the way round,
    /// clockwise from the top.
    fn arc(&mut self, cx: f32, cy: f32, r: f32, width: f32, fraction: f32, colour: [u8; 4]) {
        if fraction <= 0.0 {
            return;
        }
        let outer = r + width / 2.0;
        self.fill(
            [cx - outer, cy - outer, cx + outer, cy + outer],
            colour,
            |px, py| {
                let (dx, dy) = (px - cx, py - cy);
                if ((dx * dx + dy * dy).sqrt() - r).abs() > width / 2.0 {
                    return false;
                }
                let mut turn = dx.atan2(-dy);
                if turn < 0.0 {
                    turn += std::f32::consts::TAU;
                }
                turn / std::f32::consts::TAU <= fraction
            },
        );
    }

    /// A padlock `size` pixels tall centred on (`cx`, `cy`): shut, or with
    /// its shackle lifted open.
    fn padlock(&mut self, cx: f32, cy: f32, size: f32, shut: bool, colour: [u8; 4]) {
        let (bw, bh) = (size * 0.78, size * 0.56);
        let body_top = cy + size / 2.0 - bh;
        let r = size * 0.24;
        let thick = size * 0.11;
        let lift = if shut { 0.0 } else { size * 0.16 };
        let top = body_top - size * 0.12 - lift;
        // The shackle: a half ring over two legs; open, its right leg is
        // short of the body.
        self.fill(
            [
                cx - r - thick,
                top - r - thick,
                cx + r + thick,
                body_top + 1.0,
            ],
            colour,
            |px, py| {
                let (dx, dy) = (px - cx, py - top);
                if dy <= 0.0 {
                    return ((dx * dx + dy * dy).sqrt() - r).abs() <= thick / 2.0;
                }
                let leg = (dx.abs() - r).abs() <= thick / 2.0;
                let reaches = if dx > 0.0 && !shut {
                    py <= top + size * 0.06
                } else {
                    py <= body_top + 1.0
                };
                leg && reaches
            },
        );
        self.rounded_rect(cx - bw / 2.0, body_top, bw, bh, size * 0.1, colour);
        // The keyhole.
        self.circle(cx, body_top + bh * 0.42, size * 0.07, BACKGROUND);
    }

    /// `text` broken into lines no wider than `room` at `size` pixels.
    fn wrap(&self, size: f32, text: &str, room: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut line = String::new();
        for word in text.split_whitespace() {
            let longer = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if self.measure(size, &longer) > room && !line.is_empty() {
                lines.push(std::mem::replace(&mut line, word.to_owned()));
            } else {
                line = longer;
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
        lines
    }

    /// How wide `text` is at `size` pixels.
    fn measure(&self, size: f32, text: &str) -> f32 {
        let scaled = self.font.as_scaled(PxScale::from(size));
        let mut width = 0.0;
        let mut last = None;
        for c in text.chars() {
            let id = scaled.glyph_id(c);
            if let Some(last) = last {
                width += scaled.kern(last, id);
            }
            width += scaled.h_advance(id);
            last = Some(id);
        }
        width
    }

    /// Writes `text` with its baseline at `y`, cut short (with "…") past
    /// `room` pixels.
    fn text(&mut self, x: f32, y: f32, size: f32, text: &str, colour: [u8; 4], room: f32) {
        let mut shown: String = text.to_owned();
        if self.measure(size, &shown) > room {
            while !shown.is_empty() && self.measure(size, &format!("{shown}…")) > room {
                shown.pop();
            }
            shown.push('…');
        }
        let scaled = self.font.as_scaled(PxScale::from(size));
        let mut caret = x;
        let mut last = None;
        let mut glyphs = Vec::new();
        for c in shown.chars() {
            let id = scaled.glyph_id(c);
            if let Some(last) = last {
                caret += scaled.kern(last, id);
            }
            glyphs.push(id.with_scale_and_position(size, point(caret, y)));
            caret += scaled.h_advance(id);
            last = Some(id);
        }
        for glyph in glyphs {
            if let Some(outline) = self.font.outline_glyph(glyph) {
                let bounds = outline.px_bounds();
                let mut covered = Vec::new();
                outline.draw(|gx, gy, cover| covered.push((gx, gy, cover)));
                for (gx, gy, cover) in covered {
                    self.blend(
                        bounds.min.x as i64 + gx as i64,
                        bounds.min.y as i64 + gy as i64,
                        colour,
                        cover,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A palm menu button's dwell bar starts as a rectangle exactly as
    /// wide as its rounding: at an awkward place that once panicked
    /// (`f32::clamp` with its bounds a rounding error apart).
    #[test]
    fn a_rectangle_as_wide_as_its_rounding_draws_without_panicking() {
        let mut canvas = Canvas::new(400, 64);
        for x in [262.30194_f32, 0.1, 17.7, 333.333] {
            canvas.rounded_rect(x, 20.0, 12.0, 12.0, 6.0, [0, 200, 0, 255]);
            canvas.rounded_rect(x, 20.0, 0.3, 12.0, 6.0, [0, 200, 0, 255]);
        }
    }

    fn panel() -> PanelView {
        PanelView {
            title: "Recording 0:12".to_owned(),
            tone: Tone::Recording,
            big: None,
            detail: "Take 3 · Head, body and arms + fingers".to_owned(),
            lights: vec![
                ("Head".to_owned(), Light::Seen),
                ("Left hand".to_owned(), Light::Seen),
                ("Right hand".to_owned(), Light::Guessed),
                ("Body".to_owned(), Light::Off),
            ],
            locks: vec![
                LockLamp {
                    hand: "Left hand".to_owned(),
                    locked: true,
                    changing: None,
                },
                LockLamp {
                    hand: "Right hand".to_owned(),
                    locked: false,
                    changing: Some(0.6),
                },
            ],
            flags: vec!["Mirror".to_owned()],
            hints: vec![
                "A record / stop   B calibrate   X save   Y mirror".to_owned(),
                "Bare hands: turn a palm toward you for the menu".to_owned(),
            ],
            figure: vec![
                [Vec2::new(0.5, 0.9), Vec2::new(0.5, 0.5)],
                [Vec2::new(0.3, 0.75), Vec2::new(0.7, 0.75)],
            ],
            hands: None,
            body: None,
        }
    }

    fn pixel(image: &Image, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * image.width + x) * 4) as usize;
        image.pixels[i..i + 4].try_into().unwrap()
    }

    /// Writes `image` as a raw file for a look, when asked
    /// (`AXCENITY_SNAPSHOTS=folder`).
    fn keep(image: &Image, name: &str) {
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            let path = std::path::Path::new(&folder)
                .join(format!("{name}-{}x{}.rgba", image.width, image.height));
            std::fs::write(path, &image.pixels).unwrap();
        }
    }

    #[test]
    fn the_panel_draws_its_text_lights_and_figure() {
        let image = draw_panel(&panel());
        assert_eq!(
            image.pixels.len(),
            (PANEL_PIXELS[0] * PANEL_PIXELS[1] * 4) as usize
        );
        // The recording light is red, over the dark background.
        let at = |x: u32, y: u32| {
            let i = ((y * image.width + x) * 4) as usize;
            [image.pixels[i], image.pixels[i + 1], image.pixels[i + 2]]
        };
        assert_eq!(at(58, 70), [RED[0], RED[1], RED[2]]);
        // The corners are see-through (rounded).
        assert_eq!(image.pixels[3], 0);
        keep(&image, "panel");
        let counting = draw_panel(&PanelView {
            big: Some("3".to_owned()),
            tone: Tone::Warning,
            title: "Get ready".to_owned(),
            ..panel()
        });
        assert_ne!(counting, image);
        keep(&counting, "panel-counting");
    }

    #[test]
    fn the_panel_shows_the_characters_pictures_where_given() {
        let solid = |[w, h]: [u32; 2], colour: [u8; 4]| {
            Picture(Arc::new(Image {
                width: w,
                height: h,
                pixels: colour.repeat((w * h) as usize),
            }))
        };
        let image = draw_panel(&PanelView {
            hands: Some(solid(HANDS_PICTURE, [200, 40, 40, 255])),
            body: Some(solid(BODY_PICTURE, [40, 200, 40, 255])),
            ..panel()
        });
        keep(&image, "panel-pictures");
        let hands_middle = (TEXT_WIDTH + 10.0) as u32 + HANDS_PICTURE[0] / 2;
        let body_middle = (TEXT_WIDTH + 20.0) as u32 + HANDS_PICTURE[0] + BODY_PICTURE[0] / 2;
        assert_eq!(pixel(&image, hands_middle, 320), [200, 40, 40, 255]);
        assert_eq!(pixel(&image, body_middle, 320), [40, 200, 40, 255]);
        // The pictures' corners are rounded off.
        let corner = pixel(&image, TEXT_WIDTH as u32 + 10, 20);
        assert_ne!(corner, [200, 40, 40, 255]);
    }

    #[test]
    fn a_caption_is_light_text_on_a_dark_card_with_round_ends() {
        let image = draw_caption("Pinch to click", 400, 80);
        assert_eq!((image.width, image.height), (400, 80));
        // The corners are outside the rounding: clear.
        assert_eq!(pixel(&image, 1, 1)[3], 0);
        // The card is dark, and some of its middle row is the text's light.
        let row: Vec<[u8; 4]> = (0..400).map(|x| pixel(&image, x, 40)).collect();
        assert!(row.iter().any(|p| p[0] > 200), "no text");
        assert!(row.iter().filter(|p| p[3] > 0).all(|p| p[3] >= 200));
        assert_eq!(pixel(&image, 30, 40), BACKGROUND);
    }

    #[test]
    fn a_badge_shows_locked_open_and_locking() {
        let locked = draw_badge(true, None);
        let free = draw_badge(false, None);
        let locking = draw_badge(false, Some(0.5));
        keep(&locked, "badge-locked");
        keep(&locking, "badge-locking");
        assert_eq!(locked.width, BADGE_PIXELS[0]);
        // Locked: a blue ring all round; free: no ring.
        let ring_top = (80, 80 - 66);
        let ring_left = (80 - 66, 80);
        assert_eq!(pixel(&locked, ring_top.0, ring_top.1)[..3], LOCKED[..3]);
        assert_ne!(pixel(&free, ring_top.0, ring_top.1)[..3], LOCKED[..3]);
        // Locking halfway: the right half of the ring is amber, the left
        // still grey.
        assert_eq!(pixel(&locking, 80 + 66, 80)[..3], AMBER[..3]);
        assert_eq!(pixel(&locking, ring_left.0, ring_left.1)[..3], GREY[..3]);
        // Open and shut padlocks differ.
        keep(&free, "badge-free");
        assert_ne!(draw_badge(false, Some(0.0)), draw_badge(true, Some(0.0)));
    }

    #[test]
    fn a_badge_floats_over_the_palm_facing_the_eyes() {
        let palm = Vec3::new(-0.2, 1.2, -0.4);
        let hand = Hand::new([Pose::new(palm, Quat::IDENTITY); crate::frame::HAND_JOINTS]);
        let head = Pose::new(Vec3::new(0.0, 1.6, 0.0), Quat::IDENTITY);
        let pose = badge_pose(&hand, &head);
        let palm = hand.joint(HandJoint::Palm).position;
        assert!((pose.position - palm - Vec3::Y * BADGE_OVER_HAND).length() < 1e-5);
        let toward = (head.position - pose.position).normalize();
        assert!((pose.orientation * Vec3::Z).dot(toward) > 0.99);
    }

    #[test]
    fn menu_buttons_are_found_where_they_are_drawn() {
        let view = MenuView {
            buttons: [
                "Record",
                "Calibrate",
                "Save",
                "Mirror",
                "Hide panel",
                "Stop",
            ]
            .into_iter()
            .map(|label| MenuButton {
                label: label.to_owned(),
                on: label == "Mirror",
            })
            .collect(),
            hovered: Some(1),
            progress: 0.5,
        };
        keep(&draw_menu(&view), "menu");
        let size = MENU_SIZE;
        assert_eq!(
            menu_button_at(Vec2::new(-size.x / 4.0, size.y / 3.0), 6),
            Some(0)
        );
        assert_eq!(
            menu_button_at(Vec2::new(size.x / 4.0, size.y / 3.0), 6),
            Some(1)
        );
        assert_eq!(
            menu_button_at(Vec2::new(size.x / 4.0, -size.y / 3.0), 6),
            Some(5)
        );
        assert_eq!(menu_button_at(Vec2::new(size.x, 0.0), 6), None);
        // One button fills the menu.
        assert_eq!(menu_button_at(Vec2::new(0.07, -0.05), 1), Some(0));
    }

    #[test]
    fn the_panel_stays_put_until_the_head_turns_away() {
        let mut follow = PanelFollow::default();
        let head = Pose::new(Vec3::new(0.0, 1.6, 0.0), Quat::IDENTITY);
        let first = follow.update(&head);
        assert!((first.position - Vec3::new(0.0, 1.38, -0.85)).length() < 1e-4);
        // A small look aside: it stays.
        let glance = Pose::new(head.position, Quat::from_rotation_y(0.3));
        assert_eq!(follow.update(&glance).position, first.position);
        // Turned right round: it drifts in front again.
        let behind = Pose::new(head.position, Quat::from_rotation_y(std::f32::consts::PI));
        let mut pose = follow.update(&behind);
        for _ in 0..200 {
            pose = follow.update(&behind);
        }
        assert!((pose.position - Vec3::new(0.0, 1.38, 0.85)).length() < 0.02);
        // It faces the eyes: its +Z points at the head.
        let toward = (behind.position - pose.position).normalize();
        assert!((pose.orientation * Vec3::Z).dot(toward) > 0.99);
    }
}
