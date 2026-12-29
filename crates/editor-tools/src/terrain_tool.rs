//! The Terrain Studio's tools: their names, icons, hints and keys. The
//! Terrain Studio itself is in the editor; the tool list lives here so the
//! shortcut table can name each tool.

use axcenity_editor_kit::theme::icons;
use axcenity_locale::tr;
use eframe::egui;

/// One of the Terrain Studio's tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TerrainTool {
    Raise,
    Smooth,
    Flatten,
    /// Ramps and level pads with sides sloping back to the land
    /// (`terrain::grade`): two clicks, not a brush stroke.
    Grade,
    /// A river carved along clicked points, with water falling downstream
    /// (`terrain::river`).
    River,
    /// A tunnel's mouth cut into a hillside: a level cutting up to an
    /// upright face with the opening holed (`terrain::mouth`). One click.
    Mouth,
    /// The ground along a waterline shaped as a beach, a cliff or a quay
    /// (`terrain::coast`). Clicks along the water's edge.
    Coast,
    Sculpt,
    Stamp,
    Noise,
    Holes,
    Paint,
    Grass,
    Water,
    Auto,
    Generate,
    Erode,
    Masks,
}

impl TerrainTool {
    pub const SCULPTING: [TerrainTool; 11] = [
        TerrainTool::Raise,
        TerrainTool::Smooth,
        TerrainTool::Flatten,
        TerrainTool::Grade,
        TerrainTool::River,
        TerrainTool::Mouth,
        TerrainTool::Coast,
        TerrainTool::Sculpt,
        TerrainTool::Stamp,
        TerrainTool::Noise,
        TerrainTool::Holes,
    ];
    pub const MATERIALS: [TerrainTool; 4] = [
        TerrainTool::Paint,
        TerrainTool::Grass,
        TerrainTool::Water,
        TerrainTool::Auto,
    ];
    pub const WHOLE: [TerrainTool; 3] = [
        TerrainTool::Generate,
        TerrainTool::Erode,
        TerrainTool::Masks,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TerrainTool::Raise => tr("Raise / Lower"),
            TerrainTool::Smooth => tr("Smooth"),
            TerrainTool::Flatten => tr("Flatten"),
            TerrainTool::Grade => tr("Grade"),
            TerrainTool::River => tr("River"),
            TerrainTool::Mouth => tr("Tunnel Mouth"),
            TerrainTool::Coast => tr("Coast"),
            TerrainTool::Sculpt => tr("Sculpt"),
            TerrainTool::Stamp => tr("Stamp"),
            TerrainTool::Noise => tr("Noise"),
            TerrainTool::Holes => tr("Holes"),
            TerrainTool::Paint => tr("Paint"),
            TerrainTool::Grass => tr("Grass"),
            TerrainTool::Water => tr("Water"),
            TerrainTool::Auto => tr("Auto Materials"),
            TerrainTool::Generate => tr("Generate"),
            TerrainTool::Erode => tr("Erosion"),
            TerrainTool::Masks => tr("Masks"),
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            TerrainTool::Raise => icons::ARROWS_DOWN_UP,
            TerrainTool::Smooth => icons::WAVES,
            TerrainTool::Flatten => icons::EQUALS,
            TerrainTool::Grade => icons::BULLDOZER,
            TerrainTool::River => icons::PATH,
            TerrainTool::Mouth => icons::DOOR_OPEN,
            TerrainTool::Coast => icons::LIGHTHOUSE,
            TerrainTool::Sculpt => icons::MOUNTAINS,
            TerrainTool::Stamp => icons::STAMP,
            TerrainTool::Noise => icons::DOTS_NINE,
            TerrainTool::Holes => icons::CIRCLE_DASHED,
            TerrainTool::Paint => icons::PAINT_BRUSH,
            TerrainTool::Grass => icons::PLANT,
            TerrainTool::Water => icons::DROP,
            TerrainTool::Auto => icons::MAGIC_WAND,
            TerrainTool::Generate => icons::PLANET,
            TerrainTool::Erode => icons::CLOUD_RAIN,
            TerrainTool::Masks => icons::FUNNEL,
        }
    }

    /// Its key while the Terrain Studio has a tool, from the shortcut
    /// table: 1 to 9, then 0.
    pub fn key(self) -> Option<egui::Key> {
        crate::shortcuts::Action::TerrainTool(self)
            .keys()
            .first()
            .map(|chord| chord.logical_key)
    }

    pub fn all() -> impl Iterator<Item = TerrainTool> {
        Self::SCULPTING
            .into_iter()
            .chain(Self::MATERIALS)
            .chain(Self::WHOLE)
    }

    /// True for the tools used by brushing the terrain in the viewport.
    pub fn is_brush(self) -> bool {
        Self::SCULPTING.contains(&self)
            || matches!(
                self,
                TerrainTool::Paint | TerrainTool::Grass | TerrainTool::Water
            )
    }

    /// One line on how to use it.
    pub fn hint(self) -> &'static str {
        match self {
            TerrainTool::Raise => tr("Drag to raise the ground. Hold Shift to lower it."),
            TerrainTool::Smooth => tr("Drag to even out bumps. Big shapes stay."),
            TerrainTool::Flatten => tr(
                "Drag to level the ground to the height where you start. Alt+click picks a height.",
            ),
            TerrainTool::Grade => tr(
                "Click two points for a ramp between them, or two corners for a level pad. Its sides slope back to the land. Esc lets go of the first point.",
            ),
            TerrainTool::River => tr(
                "Click along where the river runs, then double-click or press Enter. It's dug in with water that runs downhill. Backspace takes back a point; Esc lets go.",
            ),
            TerrainTool::Mouth => tr(
                "Click at the foot of a slope where a tunnel starts. It cuts a level cutting into the hill up to an upright face and opens the tunnel's mouth there.",
            ),
            TerrainTool::Coast => tr(
                "Click along the water's edge to shape it as a beach, a cliff or a quay. Double-click or press Enter to finish.",
            ),
            TerrainTool::Sculpt => tr("Drag to shape hills, ridges, valleys and cliffs."),
            TerrainTool::Stamp => tr("Click to stamp a shape. Shift stamps it upside down."),
            TerrainTool::Noise => tr("Drag to roughen the ground. Shift flips the bumps."),
            TerrainTool::Holes => {
                tr("Drag to cut holes for cave mouths and tunnels. Shift fills them back in.")
            }
            TerrainTool::Paint => tr(
                "Drag to paint the chosen layer. Shift erases back to the automatic materials. Alt+click picks a layer.",
            ),
            TerrainTool::Grass => tr(
                "Drag to paint the chosen grass. It sways in the wind. Shift erases it. Alt+click picks the grass there.",
            ),
            TerrainTool::Water => tr(
                "Drag to paint water: ponds, lakes and rivers at a level of their own. Shift removes it. Alt+click the ground to pick the level.",
            ),
            TerrainTool::Auto => tr("Lay layers down by height and slope. Painting still wins."),
            TerrainTool::Generate => tr(
                "Pick a landscape by its picture, then adjust it. The view shows it as you change it.",
            ),
            TerrainTool::Erode => tr("Wear the landscape down with rain or gravity."),
            TerrainTool::Masks => tr("Limit every brush to some heights or slopes."),
        }
    }
}
