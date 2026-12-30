//! A road's weeds (`TerrainPath.Weeds`, `procedural::road_weeds`): their
//! models are the built-in edge weeds and the joint grass, written into the project's
//! `assets/plants/` the first time a road grows one, as Insert ▸ Nature ▸
//! Edge weeds does.

use axcenity_core::{ClassName, Value};
use axcenity_procedural::road_weeds::KINDS;

use super::EditorApp;

impl EditorApp {
    /// Writes into the project the weed models roads have grown (`Weeds`
    /// above 0) that aren't there yet. Run after the generators, so a weed
    /// is drawn as soon as its model is written.
    pub(super) fn install_used_road_weeds(&mut self) {
        let Some(project) = self.project.as_ref().map(|p| p.folder.clone()) else {
            return;
        };
        // The models already looked for in a project, so each is looked
        // for once.
        static THERE: std::sync::Mutex<Option<(std::path::PathBuf, Vec<&'static str>)>> =
            std::sync::Mutex::new(None);
        let mut there = THERE.lock().unwrap_or_else(|p| p.into_inner());
        if there.as_ref().is_none_or(|(folder, _)| *folder != project) {
            *there = Some((project.clone(), Vec::new()));
        }
        let Some((_, known)) = there.as_mut() else {
            return;
        };
        if known.len() == KINDS.len() {
            return;
        }
        let mut used: Vec<&'static str> = Vec::new();
        for path in self.world.all_below(self.world.workspace(), |class| {
            class == ClassName::TerrainPath
        }) {
            let Some(path) = self.world.get(path) else {
                continue;
            };
            if path
                .property("Weeds")
                .and_then(Value::as_number)
                .unwrap_or(0.0)
                <= 0.0
            {
                continue;
            }
            for &child in path.children() {
                let Some(part) = self.world.get(child) else {
                    continue;
                };
                if part.name() != axcenity_procedural::road_weeds::PIECE {
                    continue;
                }
                let mesh = part.property("MeshId").and_then(Value::as_str);
                if let Some(weed) = KINDS.iter().find(|weed| Some(weed.model) == mesh)
                    && !known.contains(&weed.model)
                    && !used.contains(&weed.model)
                {
                    used.push(weed.model);
                }
            }
        }
        for model in used {
            // Not tried again, whether it's written or not.
            known.push(model);
            match super::terrain::plants::write_plant(&project, model) {
                Ok(_) => self.assets.forget(model),
                Err(error) => self.output.warning(format!(
                    "The road's weed model {model} couldn't be written: {error}."
                )),
            }
        }
    }
}

#[cfg(test)]
#[path = "road_weeds_tests.rs"]
mod tests;
