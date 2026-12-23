//! Behavior trees: the nodes a NavigationAgent's AI graph offers, for the
//! generic graph editor.
//!
//! A tree is its own asset, `assets/ai/<Name>.behaviortree.json`, in the
//! same file shape as any [`NodeGraph`]. Wires go from a parent's child
//! pin to a child's plain input, so the white exec pins are the tree's
//! branches. What each node does, and checking a tree, belong to the `nav`
//! crate, which runs trees during Play (`nav::BehaviorTree`); the kinds,
//! fields and pins here must match it.

use crate::node_graph::*;

/// Where new behavior trees go.
pub const BEHAVIOR_TREES_FOLDER: &str = "assets/ai";
/// A behavior tree's file ending.
pub const BEHAVIOR_TREE_SUFFIX: &str = ".behaviortree.json";

/// The project path of the behavior tree called `name`.
pub fn behavior_tree_path(name: &str) -> String {
    format!("{BEHAVIOR_TREES_FOLDER}/{name}{BEHAVIOR_TREE_SUFFIX}")
}

/// Whether `path` is a behavior tree's file.
pub fn is_behavior_tree(path: &str) -> bool {
    path.to_lowercase().ends_with(BEHAVIOR_TREE_SUFFIX)
}

/// A tree's name: its file's name without the ending.
pub fn behavior_tree_name(path: &str) -> &str {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.get(..file.len().saturating_sub(BEHAVIOR_TREE_SUFFIX.len()))
        .filter(|_| is_behavior_tree(file))
        .unwrap_or(file)
}

/// A field typed as text: numbers are checked by `nav` when the tree loads.
const fn number(name: &'static str, default: &'static str) -> FieldSpec {
    FieldSpec {
        name,
        kind: FieldKind::Text,
        default,
    }
}

const IN: PinSpec = PinSpec::exec("");
/// A decorator's one child: the step it changes.
const CHILD: PinSpec = PinSpec::exec("");
/// A composite's children, tried in this order.
const CHILDREN: &[PinSpec] = &[
    PinSpec::exec("1"),
    PinSpec::exec("2"),
    PinSpec::exec("3"),
    PinSpec::exec("4"),
];
const POINT: &[FieldSpec] = &[number("X", "0"), number("Y", "0"), number("Z", "0")];

/// Every node a behavior tree offers, in the node menu's order.
pub const BEHAVIOR_NODES: &[NodeSpec] = &[
    NodeSpec {
        kind: "root",
        title: tr_key("Root"),
        category: tr_key("Root"),
        help: tr_key("Where the tree starts. Every frame of Play, it runs what's wired to it."),
        fields: &[],
        inputs: &[],
        outputs: &[PinSpec::exec("")],
    },
    NodeSpec {
        kind: "selector",
        title: tr_key("Selector"),
        category: tr_key("Composites"),
        help: tr_key(
            "Tries 1, 2, 3 and 4 in turn, from 1 every frame, and stops at the first that \
               succeeds or is still running. Fails when they all fail. So an earlier branch \
               that starts to succeed (Sees Player?) takes over from a later one.",
        ),
        fields: &[],
        inputs: &[IN],
        outputs: CHILDREN,
    },
    NodeSpec {
        kind: "sequence",
        title: tr_key("Sequence"),
        category: tr_key("Composites"),
        help: tr_key(
            "Runs 1, 2, 3 and 4 in turn, each once the one before succeeds, and succeeds \
               when they all have. Fails at the first that fails. Its conditions (the ? \
               nodes) are checked again every frame, so one turning false stops it.",
        ),
        fields: &[],
        inputs: &[IN],
        outputs: CHILDREN,
    },
    NodeSpec {
        kind: "sees_player",
        title: tr_key("Sees Player?"),
        category: tr_key("Conditions"),
        help: tr_key(
            "Succeeds while the agent sees the player character (its SeesPlayer), and fails \
               otherwise.",
        ),
        fields: &[],
        inputs: &[IN],
        outputs: &[],
    },
    NodeSpec {
        kind: "hears_player",
        title: tr_key("Hears Player?"),
        category: tr_key("Conditions"),
        help: tr_key(
            "Succeeds while the agent hears a Sound playing in the player character (its \
               HearsPlayer), and fails otherwise.",
        ),
        fields: &[],
        inputs: &[IN],
        outputs: &[],
    },
    NodeSpec {
        kind: "chase_player",
        title: tr_key("Chase Player"),
        category: tr_key("Actions"),
        help: tr_key(
            "Walks to the player character, following them as they move. Succeeds once it's \
               beside them; fails when there's no player character or no way to them.",
        ),
        fields: &[],
        inputs: &[IN],
        outputs: &[],
    },
    NodeSpec {
        kind: "move_to",
        title: tr_key("Move To"),
        category: tr_key("Actions"),
        help: tr_key(
            "Sets the agent's Destination to this point and walks there. Succeeds when it \
               arrives; fails when it can't reach it or is blocked.",
        ),
        fields: POINT,
        inputs: &[IN],
        outputs: &[],
    },
    NodeSpec {
        kind: "set_destination",
        title: tr_key("Set Destination"),
        category: tr_key("Actions"),
        help: tr_key(
            "Sets the agent's Destination to this point and succeeds at once, without \
               waiting for it to get there.",
        ),
        fields: POINT,
        inputs: &[IN],
        outputs: &[],
    },
    NodeSpec {
        kind: "wait",
        title: tr_key("Wait"),
        category: tr_key("Actions"),
        help: tr_key("Keeps running for this many seconds, then succeeds."),
        fields: &[number(tr_key("Seconds"), "1")],
        inputs: &[IN],
        outputs: &[],
    },
    NodeSpec {
        kind: "inverter",
        title: tr_key("Inverter"),
        category: tr_key("Decorators"),
        help: tr_key(
            "Runs the step wired to it and turns its answer round: success becomes failure \
               and failure success. Running stays running. Over a ? node it asks the \
               opposite (Inverter, Sees Player? is \"doesn't see the player\").",
        ),
        fields: &[],
        inputs: &[IN],
        outputs: &[CHILD],
    },
    NodeSpec {
        kind: "cooldown",
        title: tr_key("Cooldown"),
        category: tr_key("Decorators"),
        help: tr_key(
            "Runs the step wired to it, then fails for this many seconds after that step \
               finishes, without running it. Use it so an action (a shout, an attack) can't \
               happen every frame.",
        ),
        fields: &[number(tr_key("Seconds"), "2")],
        inputs: &[IN],
        outputs: &[CHILD],
    },
    NodeSpec {
        kind: "repeat",
        title: tr_key("Repeat"),
        category: tr_key("Decorators"),
        help: tr_key(
            "Runs the step wired to it again each time it succeeds, Count times in all, \
               then succeeds. Fails as soon as it fails. A Count of 0 repeats for as long as \
               it keeps succeeding.",
        ),
        fields: &[number(tr_key("Count"), "3")],
        inputs: &[IN],
        outputs: &[CHILD],
    },
    NodeSpec {
        kind: "attribute_is",
        title: tr_key("Attribute Is?"),
        category: tr_key("Conditions"),
        help: tr_key(
            "Succeeds while the NavigationAgent has the attribute Name set to Value, and \
               fails otherwise. Value is compared as written: true, false, a number or text. \
               Scripts set attributes with SetAttribute, so this is how a script steers the \
               tree.",
        ),
        fields: &[number(tr_key("Name"), ""), number(tr_key("Value"), "true")],
        inputs: &[IN],
        outputs: &[],
    },
    NodeSpec {
        kind: "set_attribute",
        title: tr_key("Set Attribute"),
        category: tr_key("Actions"),
        help: tr_key(
            "Sets the attribute Name on the NavigationAgent to Value (true, false, a number \
               or text) and succeeds at once. Scripts see it with GetAttribute and \
               GetAttributeChangedSignal.",
        ),
        fields: &[number(tr_key("Name"), ""), number(tr_key("Value"), "true")],
        inputs: &[IN],
        outputs: &[],
    },
];

/// The behavior tree's nodes, as a library for the graph editor.
pub struct BehaviorNodes;

impl NodeLibrary for BehaviorNodes {
    fn specs(&self) -> &[NodeSpec] {
        BEHAVIOR_NODES
    }
}

/// A new tree: a Root and nothing under it yet.
pub fn new_behavior_tree() -> NodeGraph {
    let mut graph = NodeGraph::default();
    graph.add_node(&BEHAVIOR_NODES[0], [40.0, 120.0]);
    graph
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_is_named_after_its_file() {
        let path = behavior_tree_path("Guard");
        assert_eq!(path, "assets/ai/Guard.behaviortree.json");
        assert!(is_behavior_tree(&path));
        assert_eq!(behavior_tree_name(&path), "Guard");
        assert!(!is_behavior_tree(
            "assets/animations/Hero.statemachine.json"
        ));
        assert_eq!(
            behavior_tree_name("Hero.statemachine.json"),
            "Hero.statemachine.json"
        );
    }

    #[test]
    fn a_new_tree_has_one_root_and_children_wire_from_composites() {
        let mut graph = new_behavior_tree();
        assert_eq!(graph.nodes.len(), 1);
        assert_eq!(graph.nodes[0].kind, "root");
        let library = BehaviorNodes;
        let selector = graph.add_node(library.spec("selector").unwrap(), [0.0; 2]);
        let sees = graph.add_node(library.spec("sees_player").unwrap(), [0.0; 2]);
        let root = graph.nodes[0].id;
        graph
            .connect(&library, PinRef::new(root, ""), PinRef::new(selector, ""))
            .unwrap();
        graph
            .connect(&library, PinRef::new(selector, "1"), PinRef::new(sees, ""))
            .unwrap();
        // A child can't be wired back to its own parent.
        assert!(
            graph
                .connect(&library, PinRef::new(selector, "2"), PinRef::new(root, ""))
                .is_err()
        );
        assert_eq!(graph.wires.len(), 2);
    }
}
