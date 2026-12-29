//! The Place panel's Lights group (`place_browser.rs`): a Point, a Spot
//! and a Rect light, on their own (no lamp part), as the ribbon's Lighting
//! menu has them. A click picks the Lighting tool for that kind
//! ([`EditorApp::arm_light`]), so placing is the tool's own
//! (`viewport/light_place.rs`: a click in the Scene view puts one there,
//! over a floor or off a wall, and the tool stays on); clicked again, it
//! goes back to Select.

use axcenity_core::ClassName;
use axcenity_locale::tr_key;

use super::*;
use crate::viewport::floor_plan::PlanTool;

/// The street kit's lamps the group lists first, above the plain lights
/// (people look for a lamp before a bare light): the same pieces Roads
/// lists, placed the same way.
pub(in crate::app) const LAMPS: [&str; 5] = [
    "StreetLightLantern",
    "StreetLightCobraHead",
    "StreetLightCobraHeadPlate",
    "StreetLightHighMast",
    "LotLight",
];

/// Each light the group lists: its class, its id in the panel, its name
/// and what it is.
pub(in crate::app) const LIGHTS: [(ClassName, &str, &str, &str); 3] = [
    (
        ClassName::PointLight,
        "light:Point",
        tr_key("Point Light"),
        tr_key("Every way, like a bulb"),
    ),
    (
        ClassName::SpotLight,
        "light:Spot",
        tr_key("Spot Light"),
        tr_key("A cone, like a flashlight"),
    ),
    (
        ClassName::RectLight,
        "light:Rect",
        // "Rect Light" is its class's name: a search for it still finds
        // it (the id says Rect).
        tr_key("Panel Light"),
        tr_key("A panel, like a window"),
    ),
];

impl EditorApp {
    /// Picks the Lighting tool to place a `class` light, putting the other
    /// placing tools down; or, picked already, puts it down (back to
    /// Select).
    pub(in crate::app) fn arm_light(&mut self, class: ClassName) {
        if self.tool == Tool::Lighting && self.build.light == class {
            self.tool = Tool::Select;
            return;
        }
        self.put_piece_down();
        self.put_left_button_tools_away();
        if self.viewport.plan.tool != PlanTool::Select {
            self.viewport.plan.stop();
            self.viewport.plan.tool = PlanTool::Select;
        }
        self.pick_light_to_place(class);
    }

    /// The Lights tile whose light the Lighting tool places now, by its id.
    pub(in crate::app) fn armed_light(&self) -> Option<&'static str> {
        if self.tool != Tool::Lighting {
            return None;
        }
        LIGHTS
            .iter()
            .find(|(class, ..)| *class == self.build.light)
            .map(|(_, id, ..)| *id)
    }
}
