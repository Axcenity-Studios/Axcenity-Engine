//! A fracture's connections (AP3a): which of its pieces touch which, how
//! much face they share, and which rest on something anchored. Generate
//! (`mesh_edit`) writes it beside the pieces' `.glb` as
//! `<name>.fracture.json`; physics reads it to break a part a piece at a
//! time (`docs/architecture/fracture.md`).
//!
//! Everything is in the pieces' file units, the part's own space: physics
//! stretches it to the part's `Size` as it does the pieces.

use serde::{Deserialize, Serialize};

/// The version [`FractureGraph::to_json`] writes. A file of a later
/// version is not read.
pub const FRACTURE_GRAPH_VERSION: u32 = 1;

/// A fracture's pieces and how they hold together.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FractureGraph {
    pub version: u32,
    /// In the order of the `.glb`'s `Piece1`, `Piece2`, …
    pub pieces: Vec<GraphPiece>,
    /// Each pair of touching pieces once, lower index first, in order.
    pub links: Vec<GraphLink>,
    /// The pieces that rest on something anchored (indices into
    /// `pieces`, in order). Empty for a part that isn't anchored.
    #[serde(default)]
    pub supports: Vec<u32>,
    /// What its part and Fracture were when it was made (destruction D2,
    /// `mesh_edit::signature`): the editor makes the pieces again when
    /// they've changed. Empty in older files, which it leaves alone.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub made_for: String,
}

/// One piece: its object in the `.glb`, how much space it fills and where
/// its middle (center of volume) is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GraphPiece {
    pub name: String,
    pub volume: f32,
    pub center: [f32; 3],
}

/// Two pieces that share a face: its area, and the direction from `a`
/// toward `b` (one unit long).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GraphLink {
    pub a: u32,
    pub b: u32,
    pub area: f32,
    pub normal: [f32; 3],
}

impl FractureGraph {
    /// Pretty JSON, the same bytes for the same graph.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Reads one, refusing a later version or links and supports that name
    /// a piece it doesn't have.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let graph: Self = serde_json::from_str(text).map_err(|err| err.to_string())?;
        if graph.version > FRACTURE_GRAPH_VERSION {
            return Err(format!(
                "made by a later version of Axcenity (version {}; this one reads {})",
                graph.version, FRACTURE_GRAPH_VERSION
            ));
        }
        let count = graph.pieces.len() as u32;
        if graph
            .links
            .iter()
            .any(|link| link.a >= count || link.b >= count || link.a == link.b)
            || graph.supports.iter().any(|&piece| piece >= count)
        {
            return Err("a link or support names a piece that isn't there".to_owned());
        }
        Ok(graph)
    }

    /// Each piece's neighbours, by index, with the index of the link.
    pub fn neighbours(&self) -> Vec<Vec<(u32, usize)>> {
        let mut around = vec![Vec::new(); self.pieces.len()];
        for (index, link) in self.links.iter().enumerate() {
            around[link.a as usize].push((link.b, index));
            around[link.b as usize].push((link.a, index));
        }
        around
    }
}

/// Where the connections of the pieces file `pieces_id` are: the same path
/// with `.json` for `.glb` (`Wall.fracture.glb` → `Wall.fracture.json`).
/// `None` for a file that isn't a `.glb`.
pub fn fracture_graph_path(pieces_id: &str) -> Option<String> {
    let file = pieces_id.split('#').next().unwrap_or_default();
    let stem = file
        .len()
        .checked_sub(4)
        .filter(|&at| file.is_char_boundary(at) && file[at..].eq_ignore_ascii_case(".glb"))
        .map(|at| &file[..at])?;
    Some(format!("{stem}.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_graph_sits_beside_its_pieces() {
        assert_eq!(
            fracture_graph_path("assets/models/Wall.fracture.glb").as_deref(),
            Some("assets/models/Wall.fracture.json")
        );
        assert_eq!(
            fracture_graph_path("Pane.fracture.GLB#Piece2").as_deref(),
            Some("Pane.fracture.json")
        );
        assert_eq!(fracture_graph_path("asset://123"), None);
        assert_eq!(fracture_graph_path(""), None);
    }

    #[test]
    fn a_graph_round_trips_and_bad_ones_are_refused() {
        let graph = FractureGraph {
            version: FRACTURE_GRAPH_VERSION,
            pieces: vec![
                GraphPiece {
                    name: "Piece1".into(),
                    volume: 1.0,
                    center: [0.0, 0.5, 0.0],
                },
                GraphPiece {
                    name: "Piece2".into(),
                    volume: 2.0,
                    center: [1.0, 0.5, 0.0],
                },
            ],
            links: vec![GraphLink {
                a: 0,
                b: 1,
                area: 0.5,
                normal: [1.0, 0.0, 0.0],
            }],
            supports: vec![0],
            made_for: "Part;Size=…".into(),
        };
        let text = graph.to_json();
        assert_eq!(FractureGraph::from_json(&text), Ok(graph.clone()));
        assert_eq!(graph.neighbours(), vec![vec![(1, 0)], vec![(0, 0)]]);

        let mut later = graph.clone();
        later.version = FRACTURE_GRAPH_VERSION + 1;
        assert!(FractureGraph::from_json(&later.to_json()).is_err());
        let mut stray = graph.clone();
        stray.supports = vec![2];
        assert!(FractureGraph::from_json(&stray.to_json()).is_err());
        let mut own = graph;
        own.links[0].b = 0;
        assert!(FractureGraph::from_json(&own.to_json()).is_err());
    }
}
