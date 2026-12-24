//! What every block, reporter and graph node is for, in words (cohesion
//! pass CW4.1): the one catalogue behind the tooltips of the Blocks
//! palette and canvas, the Graph view's node menu and the node-graph
//! editors (UI Event Graphs, behavior trees, dialogues).
//!
//! Blocks and reporters are described by an exhaustive `match`, so a new
//! [`BlockKind`] or [`Expression`] doesn't build until it's described here.
//! Graph nodes keep their words in their [`NodeSpec`]s.

use crate::node_graph::{NodeSpec, PinType, tr_key};
use crate::{BlockKind, Expression};

/// What a block, reporter or node is, for a tooltip.
#[derive(Clone, Debug, PartialEq)]
pub struct NodeInfo {
    /// Its name, such as `When touched`.
    pub title: &'static str,
    /// What it does, in a sentence or two.
    pub description: &'static str,
    /// What it's for, as an example of use. Empty when the description says it.
    pub example: &'static str,
    /// Its inputs: each one's name and what it takes.
    pub inputs: Vec<(String, String)>,
    /// What it gives back, for a reporter or a node with outputs.
    pub output: Option<String>,
}

/// The catalogue entry for a statement or event block.
pub fn block_info(kind: &BlockKind) -> NodeInfo {
    let (title, description, example) = block_words(kind);
    NodeInfo {
        title,
        description,
        example,
        inputs: inputs_of(serde_json::to_value(kind).ok()),
        output: None,
    }
}

/// The catalogue entry for a reporter (a value block).
pub fn expression_info(expression: &Expression) -> NodeInfo {
    let (title, description, example, output) = expression_words(expression);
    NodeInfo {
        title,
        description,
        example,
        inputs: inputs_of(serde_json::to_value(expression).ok()),
        output: Some(output.to_owned()),
    }
}

/// The catalogue entry for a node of a node graph, from its spec.
pub fn node_info(spec: &NodeSpec) -> NodeInfo {
    let pin = |name: &str, ty: PinType| {
        let what = match ty {
            PinType::Exec => tr_key("what runs next"),
            PinType::Number => tr_key("a number"),
            PinType::Text => tr_key("text"),
            PinType::Bool => tr_key("true or false"),
            PinType::Vector2 => tr_key("two numbers"),
            PinType::Vector3 => tr_key("three numbers"),
            PinType::Any => tr_key("any value"),
        };
        (name.to_owned(), what.to_owned())
    };
    let outputs: Vec<String> = spec
        .outputs
        .iter()
        .filter(|output| output.ty != PinType::Exec)
        .map(|output| {
            let (name, what) = pin(output.name, output.ty);
            format!("{name}: {what}")
        })
        .collect();
    NodeInfo {
        title: spec.title,
        description: spec.help,
        example: "",
        inputs: spec
            .inputs
            .iter()
            .filter(|input| input.ty != PinType::Exec)
            .map(|input| pin(input.name, input.ty))
            .chain(spec.fields.iter().map(|field| {
                (
                    field.name.to_owned(),
                    field_help(field.name)
                        .unwrap_or(tr_key("typed on the node"))
                        .to_owned(),
                )
            }))
            .collect(),
        output: (!outputs.is_empty()).then(|| outputs.join(", ")),
    }
}

/// The inputs of a block or reporter: each field it has, but its stacks
/// of blocks, with what it takes.
fn inputs_of(value: Option<serde_json::Value>) -> Vec<(String, String)> {
    let Some(serde_json::Value::Object(fields)) = value else {
        return Vec::new();
    };
    fields
        .keys()
        .filter(|name| {
            !matches!(name.as_str(), "type" | "multiline" | "completed") && !name.ends_with("body")
        })
        .map(|name| {
            let help = field_help(name).unwrap_or("what goes in this slot");
            (name.replace('_', " "), help.to_owned())
        })
        .collect()
}

/// What an input of a block, reporter or node takes, by its name. `None`
/// for a name the catalogue doesn't know (a test checks every palette
/// block's are known).
pub fn field_help(name: &str) -> Option<&'static str> {
    Some(match name {
        "target" => tr_key("the object it acts on, picked from the tree"),
        "part" => tr_key("the part, picked from the tree"),
        "key" => tr_key("a key on the keyboard, or a value to look up by"),
        "button" => tr_key("the Button, picked from the tree"),
        "element" => tr_key("the UI element, picked from the tree"),
        "widget" => tr_key("the Slider, Toggle, Dropdown or ProgressBar"),
        "event" => tr_key("the event's name or path"),
        "sound" => tr_key("the Sound, picked from the tree"),
        "sequence" => tr_key("the Sequence (cutscene), picked from the tree"),
        "animator" => tr_key("the Animator, picked from the tree"),
        "agent" => tr_key("the NavigationAgent, picked from the tree"),
        "sense" => tr_key("seeing or hearing"),
        "follower" => tr_key("the SplineFollower, picked from the tree"),
        "which" => tr_key("which end of the spline"),
        "seat" => tr_key("the Seat, picked from the tree"),
        "prompt" => tr_key("the InteractPrompt, picked from the tree"),
        "detector" => tr_key("the Clickable, picked from the tree"),
        "command" => tr_key("the word typed in the Game Console"),
        "help" => tr_key("the line the console's help shows for it"),
        "code" => tr_key("Lua kept word for word"),
        "seconds" => tr_key("how long, in seconds"),
        "condition" => tr_key("a true-or-false value (a pointed block)"),
        "count" => tr_key("how many times"),
        "variable" => tr_key("the name each one is kept under while the blocks inside run"),
        "center" => tr_key("a position (Vector3)"),
        "radius" => tr_key("how far from the center, in units"),
        "name" => tr_key("a name"),
        "position" => tr_key("a position in the world (Vector3)"),
        "offset" => tr_key("how far to move on each axis (Vector3)"),
        "distance" => tr_key("how far, in units"),
        "orientation" => tr_key("degrees around each axis (Vector3)"),
        "rotation" => tr_key("degrees to turn around each axis (Vector3)"),
        "anchored" => tr_key("true keeps it in place; false lets physics move it"),
        "force" => tr_key("the push on each axis (Vector3)"),
        "velocity" => tr_key("units a second on each axis (Vector3)"),
        "friction" => tr_key("0 is ice, 1 is rubber"),
        "color" => tr_key("a color"),
        "text" => tr_key("text to show"),
        "layout" => tr_key("the PageLayout, picked from the tree"),
        "page" => tr_key("the name of the page's Frame"),
        "x" | "y" | "z" => tr_key("a number for that axis"),
        "r" | "g" | "b" => tr_key("how much red, green or blue, 0 to 1"),
        "value" => tr_key("the value to use"),
        "property" => tr_key("the name of a property, such as Transparency"),
        "attribute" => tr_key("the attribute's name, such as Health (letters, digits and _)"),
        "controller" => tr_key("the character controller, picked from the tree"),
        "slot" => tr_key("the save slot's number or name"),
        "checkpoint" => tr_key("the Checkpoint, picked from the tree"),
        "level" => tr_key("the level's name"),
        "spawn" => tr_key("where characters appear (empty: a SpawnPoint)"),
        "port" => tr_key("the UDP port others join on"),
        "address" => tr_key("the host's address and port, such as 192.168.1.20:47800"),
        "owner" => tr_key("a Player, or nil for the server"),
        "player" => tr_key("a Player"),
        "reason" => tr_key("what the player is told"),
        "camera_type" => tr_key("Scriptable (scripts move it) or Custom (the controller does)"),
        "intensity" => tr_key("how hard it shakes"),
        "texture" => tr_key("the picture"),
        "facing" => tr_key("the way the surface faces (Vector3)"),
        "size" => tr_key("how big, in units"),
        "language" => tr_key("a language code, such as en or fr"),
        "curve" => tr_key("the tone mapping curve"),
        "preset" => tr_key("a preset's name, such as Storm"),
        "operation" => tr_key("what to do to the ground"),
        "amount" => {
            "how much: units to raise or lower, a height to flatten to, or 0 to 1 to smooth"
        }
        "time" => tr_key("the time of day, in hours (0 to 24)"),
        "quality" => tr_key("a graphics quality level"),
        "setting" => tr_key("the graphics setting"),
        "choice" => tr_key("the setting's choice"),
        "volume" => tr_key("how loud, 0 to 10 (1 is as recorded)"),
        "pitch" => {
            tr_key("playback speed multiplier (1 is normal, 2 is double speed/higher pitch)")
        }
        "looped" => tr_key("true repeats the sound until stopped; false plays once"),
        "transparency" => tr_key("0 is solid/visible, 1 is completely invisible"),
        "material" => tr_key("the surface material (Plastic, Metal, Neon, Glass, etc.)"),
        "enabled" => tr_key("true turns the effect on, false turns it off"),
        "effect" => tr_key("the post-processing effect class inside Lighting"),
        "image" => tr_key("the project-relative image path, such as assets/textures/icon.png"),
        "parameter" => tr_key("the state machine parameter's name"),
        "state" => tr_key("the state's name"),
        "layer" => tr_key("the state machine layer's name"),
        "data_layer" => tr_key("the data layer's name, as the Layers panel shows it"),
        "active" => tr_key("true switches it on, false off"),
        "weight" => tr_key("how much it counts, 0 to 1"),
        "animation" => tr_key("the Animation, picked from the tree"),
        "spline" => tr_key("the Spline, picked from the tree"),
        "style" => tr_key("the easing curve, such as Quad"),
        "direction" => tr_key("how the easing runs (In, Out, InOut), or a direction (Vector3)"),
        "from" => tr_key("where it starts"),
        "by" => tr_key("how much to add (negative takes away)"),
        "parent" => tr_key("where the copy goes (empty: the World)"),
        "signal" => tr_key("the event to listen to, such as part.Touched"),
        "method" => tr_key("Connect, Once or ConnectParallel"),
        "params" => tr_key("the names the event's values are kept under"),
        "names" => tr_key("the names to keep the values under"),
        "values" => tr_key("the values, in order"),
        "targets" => tr_key("what to set, in order"),
        "op" => tr_key("the operator"),
        "function" => tr_key("the function to call"),
        "args" => tr_key("what to pass it, in order"),
        "local" => tr_key("whether it's local to this script"),
        "generics" => tr_key("its generic type names (Luau)"),
        "returns" => tr_key("the type it returns (Luau)"),
        "attributes" => tr_key("attributes written before it, such as @native"),
        "start" => tr_key("the first number"),
        "stop" => tr_key("the last number"),
        "step" => tr_key("how much to add each time (1 when left out)"),
        "min" => tr_key("the smallest it can be"),
        "max" => tr_key("the largest it can be"),
        "to" => tr_key("where it ends"),
        "alpha" => tr_key("how far along, 0 to 1"),
        "left" => tr_key("the first value"),
        "right" => tr_key("the second value"),
        "origin" => tr_key("where the ray starts (Vector3)"),
        "ignore" => tr_key("what the ray passes through, with everything inside it"),
        "class" => tr_key("a class name, such as BasePart"),
        "table" => tr_key("the data table's name"),
        "column" => tr_key("the column's name"),
        "row" => tr_key("a row of a data table"),
        "t" => tr_key("how far along, 0 (start) to 1 (end)"),
        "object" => tr_key("the value it's on"),
        "fields" => tr_key("the table's entries"),
        "parts" => tr_key("the text around the values"),
        "annotation" => tr_key("the type, as written"),
        "items" => tr_key("the starting items in the list, in order"),
        "list" => tr_key("the list variable to read or change"),
        "index" => tr_key("the 1-based position in the list"),
        "offset_per_clone" => tr_key("offset added for each additional clone (Vector3)"),
        "per_clone_positions" => {
            tr_key("optional list of positions (Vector3 or Transform), one per clone")
        }
        "filter" => {
            "which touching parts trigger this event (Any Part, Players Only, or Tagged / Named)"
        }
        "filter_value" => tr_key("the part Name or tag to match"),
        "cooldown" => tr_key("minimum seconds between triggers (0 runs once for a gate)"),
        "admin_only" => {
            tr_key("when true, only players with the IsAdmin attribute can run this command")
        }
        "data" => tr_key("optional payload passed to listeners"),
        "connection" => tr_key("the RBXScriptConnection to disconnect"),
        "tag" => tr_key("the tag name"),
        "remote" => tr_key("the NetworkEvent, picked from the tree"),
        "side" => {
            tr_key("whether to listen on the server (OnServerEvent) or client (OnClientEvent)")
        }
        "timeout" => tr_key("optional maximum seconds to wait before returning nil"),
        "players_only" => tr_key("when true, skip parts that don't belong to a player character"),
        "end" => tr_key("the last number (inclusive)"),
        "delay" => tr_key("seconds to wait before starting (0 runs immediately on a new thread)"),
        "branches" => tr_key("the ordered execution branches (Then 0, Then 1, ...)"),
        "space" => tr_key("whether to rotate in Local (object) or World space"),
        "duration" => tr_key("how long the transition takes, in seconds"),
        "easing" => tr_key("the easing curve (Linear, Quad, Cubic, Sine, Back, Bounce, Elastic)"),
        "wait_until_done" => tr_key("when true, pause the script until the motion finishes"),
        "multiplier" => {
            tr_key("gravity scale: 0 is anti-gravity, 0.5 is half gravity, 1 is normal")
        }
        "speed" => tr_key("speed in units per second"),
        "action" => tr_key("whether to Start, Stop, or Reverse the spline follower"),
        "output" => {
            "which field of the raycast result to return (Hit Part, Hit Position, Hit Normal, Distance, or Result)"
        }
        "fade_time" => tr_key("seconds to blend in or out"),
        "ik_control" => tr_key("the IKControl, picked from the tree"),
        "ragdoll" => tr_key("the Ragdoll, picked from the tree"),
        "repeat_count" => tr_key("how many extra times to repeat (-1 repeats forever)"),
        "reverses" => tr_key("whether the tween plays backward after reaching the goal"),
        "scale" => tr_key("how much to multiply the size (e.g. 1.2 for +20%)"),
        "tween" => tr_key("a running Tween from a Tween block's output"),
        "axis" => tr_key("X, Y, or Z"),
        "vector" => tr_key("a Vector3"),
        "substring" => tr_key("the text to search for"),
        "decimals" => tr_key("number of digits after the decimal point"),
        "moment" => {
            tr_key("sunrise, sunset, a time of day, or the start of a new day, season or year")
        }
        "hour" => tr_key("the hour of the day, 0 to 24: 18.5 is 6:30 PM"),
        "h" | "s" | "v" => tr_key("hue, saturation, or value, 0 to 1"),
        _ => return None,
    })
}

type Words = (&'static str, &'static str, &'static str);

/// Title, description and example of each block.
fn block_words(kind: &BlockKind) -> Words {
    use BlockKind as B;
    match kind {
        // Events.
        B::WhenStarted { .. } => (
            "When script starts",
            "Runs the blocks inside once, as soon as the script starts.",
            "Set the score to 0 and print a welcome.",
        ),
        B::WhenTouched { .. } => (
            "When touched",
            "Runs each time something touches the part. Outputs Other Part and Player, with optional filter and cooldown.",
            "Hurt whoever steps on a lava floor.",
        ),
        B::WhenTouchEnds { .. } => (
            "When touch ends",
            "Runs when a part stops touching this part (TouchEnded). Outputs Other Part and Player.",
            "Turn off a pressure plate when the player steps off.",
        ),
        B::WhenStreamedIn { .. } => (
            "When streamed in",
            "Runs when world streaming brings the object (or a Model's contents) back onto this device.",
            "Start a far-away windmill turning once it's near.",
        ),
        B::WhenStreamedOut { .. } => (
            "When streamed out",
            "Runs when world streaming removes the object (or a Model's contents) from this device.",
            "Pause a far-away ambient effect once it streams out.",
        ),
        B::WhenKeyPressed { .. } => (
            "When key pressed",
            "Runs each time the player presses the key. Outputs KeyCode and GameProcessed. ClientScripts only.",
            "Open the map when M is pressed.",
        ),
        B::WhenKeyReleased { .. } => (
            "When key released",
            "Runs each time the player releases the key. Outputs KeyCode and GameProcessed. ClientScripts only.",
            "Stop sprinting when LeftShift is released.",
        ),
        B::WhenPlayerJoins { .. } => (
            "When player joins",
            "Runs whenever a player joins the game (Players.PlayerAdded). Outputs Player.",
            "Give each joining player a starting inventory.",
        ),
        B::WhenPlayerLeaves { .. } => (
            "When player leaves",
            "Runs whenever a player leaves the game (Players.PlayerRemoving). Outputs Player.",
            "Save a player's progress when they disconnect.",
        ),
        B::WhenCharacterSpawns { .. } => (
            "When character spawns",
            "Runs whenever any player's character spawns (CharacterAdded). Outputs Character and Player.",
            "Equip a starter tool whenever a character spawns.",
        ),
        B::WhenPlayerDies { .. } => (
            "When player dies",
            "Runs whenever any player's character dies (Avatar.Died). Outputs Player and Character.",
            "Increment the death counter and play a sound.",
        ),
        B::WhenChildAdded { .. } => (
            "When child added",
            "Runs when a new child is parented to the object (ChildAdded). Outputs Child.",
            "React when a new enemy spawns in an Enemies folder.",
        ),
        B::WhenChildRemoved { .. } => (
            "When child removed",
            "Runs when a child is removed from the object (ChildRemoved). Outputs Child.",
            "Check if the last coin in a folder was collected.",
        ),
        B::WhenTagAdded { .. } => (
            "When tag added",
            "Runs when TagService adds the tag to any Instance. Outputs Instance.",
            "Start a burning effect when \"OnFire\" is added.",
        ),
        B::WhenTagRemoved { .. } => (
            "When tag removed",
            "Runs when TagService removes the tag from any Instance. Outputs Instance.",
            "Clean up a burning effect when \"OnFire\" is removed.",
        ),
        B::WhenRemoteFires { .. } => (
            "When remote fires",
            "Runs when a NetworkEvent fires on the server (OnServerEvent) or client (OnClientEvent). Outputs Player (server) and Data.",
            "Handle a client's \"BuyItem\" request on the server.",
        ),
        B::Disconnect { .. } => (
            "Disconnect",
            "Stops an RBXScriptConnection from firing again (connection:Disconnect()).",
            "Disconnect a temporary touch listener once triggered.",
        ),
        B::WhenClicked { .. } => (
            "When button clicked",
            "Runs each time the Button is clicked or tapped. ClientScripts only.",
            "Start the game from a Play button.",
        ),
        B::WhenMouseEnters { .. } => (
            "When pointer enters",
            "Runs when the mouse pointer comes onto the UI element. ClientScripts only.",
            "Highlight a menu item under the pointer.",
        ),
        B::WhenMouseLeaves { .. } => (
            "When pointer leaves",
            "Runs when the mouse pointer goes off the UI element. ClientScripts only.",
            "Put a highlighted menu item back.",
        ),
        B::WhenValueChanged { .. } => (
            "When value changes",
            "Runs when a Slider, Toggle, Dropdown or ProgressBar changes, by the player or a script. Read the new value from its Value.",
            "Set the music volume from a slider.",
        ),
        B::EveryFrame { .. } => (
            "Every frame",
            "Runs the blocks inside every frame, after physics.",
            "Keep a part spinning, a little each frame.",
        ),
        B::BeforePhysics { .. } => (
            "Before physics",
            "Runs the blocks inside every frame, just before physics moves things.",
            "Push a hovering platform before it falls.",
        ),
        B::BeforeRender { .. } => (
            "Before drawing",
            "Runs the blocks inside every frame, just before it's drawn. ClientScripts only.",
            "Move the camera to follow something smoothly.",
        ),
        B::WhenEventFired { .. } => (
            "When event fired",
            "Runs each time the ScriptEvent fires, from any script.",
            "Open every door when the \"alarm\" event fires.",
        ),
        B::WhenSoundEnded { .. } => (
            "When sound ends",
            "Runs when the Sound finishes playing.",
            "Play the next song when one ends.",
        ),
        B::WhenCutsceneFinished { .. } => (
            "When cutscene finishes",
            "Runs when the Sequence reaches its end, or is skipped there.",
            "Give the player control back after the intro.",
        ),
        B::WhenConnectionFails { .. } => (
            "When connection fails",
            "Runs when hosting or joining fails, a join is refused, or the connection is lost. Outputs Reason.",
            "Show a \"Connection lost\" message with the Reason.",
        ),
        B::WhenClock { .. } => (
            "When the clock reaches",
            "Runs when the Climate's clock passes sunrise, sunset or a time of day you choose, or a new day, season or year begins, on the server and on every player's device. Needs a Climate in Lighting (Lighting's Day and night cycle switch).",
            "Turn the street lights on at sunset, or open the shop at 9:00.",
        ),
        B::WhenChatMessageReceived { .. } => (
            "When chat message received",
            "Runs on every device when a chat message arrives. Outputs Message and Sender.",
            "Trigger a secret command when a player says \"open sesame\".",
        ),
        B::WhenStateChanged { .. } => (
            "When animation state changes",
            "Runs when the Animator's state machine moves to another state.",
            "Play footsteps when the character starts running.",
        ),
        B::WhenAnimationEvent { .. } => (
            "When animation event",
            "Runs when the Animator's clip passes the named event.",
            "Play a swoosh at the \"swing\" event of an attack.",
        ),
        B::WhenAgentSenses { .. } => (
            "When agent senses player",
            "Runs when the NavigationAgent starts seeing or hearing the player character.",
            "Make a guard chase the player it sees.",
        ),
        B::WhenAgentLosesPlayer { .. } => (
            "When agent loses player",
            "Runs when the NavigationAgent stops seeing or hearing the player character.",
            "Return a guard to its patrol when the player hides.",
        ),
        B::WhenAgentArrives { .. } => (
            "When agent arrives",
            "Runs when the NavigationAgent reaches its Destination.",
            "Play an idle animation when an NPC reaches its waypoint.",
        ),
        B::WhenSplineReached { .. } => (
            "When spline end reached",
            "Runs when a SplineFollower gets to the start or end of its spline.",
            "Turn a train round at the end of the line.",
        ),
        B::WhenSeatOccupied { .. } => (
            "When someone sits",
            "Runs when a character sits on the Seat.",
            "Start a ride when someone sits down.",
        ),
        B::WhenSeatVacated { .. } => (
            "When someone leaves seat",
            "Runs when a character stands up from the Seat.",
            "Stop the engine when the driver exits.",
        ),
        B::WhenLayerChanged { .. } => (
            "When layer changes",
            "Runs when a data layer (or Any layer) is switched on or off, on the server and on every player's device. Outputs Layer Name and Is Active.",
            "Play the night music when the Night layer comes on.",
        ),
        B::WhenPropertyChanged { .. } => (
            "When property changes",
            "Runs each time one property of an object changes, whoever changed it: a script, physics or the editor.",
            "Play a sound when a door's Transparency changes.",
        ),
        B::WhenAttributeChanged { .. } => (
            "When attribute changes",
            "Runs each time one of an object's attributes is set to a new value, added or removed.",
            "Update a health bar when the player's Health attribute changes.",
        ),
        B::WhenPromptTriggered { .. } => (
            "When prompt triggered",
            "Runs when the player uses the InteractPrompt: presses its key, or holds it long enough.",
            "Open a chest with \"Press E to open\".",
        ),
        B::WhenPartClicked { .. } => (
            "When part clicked",
            "Runs when the Clickable's part is clicked.",
            "Ring a doorbell when it's clicked.",
        ),
        B::WhenCommandRun { .. } => (
            "When console command",
            "Adds a command to the Game Console and runs the blocks inside when it's typed.",
            "A \"heal\" command for testing.",
        ),
        B::Unattached { .. } => (
            "Loose blocks",
            "Blocks under no event. They don't run until they're put under one.",
            "",
        ),
        B::TopCode { .. } | B::Code { .. } => (
            "Lua",
            "Lua that has no block of its own, kept word for word. It runs where it is, exactly as typed.",
            "",
        ),
        B::RunScript { .. } => (
            "Script top",
            "The statements at the top of the script, run once in order when it starts.",
            "",
        ),
        B::OnSignal { .. } => (
            "On event",
            "Runs the blocks inside each time the event fires (signal:Connect).",
            "React to any event, such as a part's Changed.",
        ),
        B::Connect { .. } => (
            "Connect",
            "Starts listening to the event from here: the blocks inside run each time it fires.",
            "Listen to a part made by the script.",
        ),
        // Control.
        B::Wait { .. } => (
            "Wait",
            "Pauses these blocks for some seconds. The rest of the game keeps going.",
            "Wait 3 seconds between waves.",
        ),
        B::WaitForEvent { .. } => (
            "Wait for event",
            "Pauses these blocks until one of an object's events next fires, such as a part's Touched.",
            "Wait until something touches the pressure plate.",
        ),
        B::WaitUntil { .. } => (
            "Wait until",
            "Pauses these blocks until the condition is true.",
            "Wait until the door is open.",
        ),
        B::Repeat { .. } => (
            "Repeat",
            "Runs the blocks inside a number of times.",
            "Spawn 10 coins.",
        ),
        B::Forever { .. } => (
            "Forever",
            "Runs the blocks inside again and again. Put a wait inside, or it never lets anything else run.",
            "Blink a light on and off.",
        ),
        B::RepeatUntil { .. } => (
            "Repeat until",
            "Runs the blocks inside again and again until the condition is true.",
            "Move a platform until it reaches the top.",
        ),
        B::If { .. } => (
            "If",
            "Runs the blocks inside only when the condition is true.",
            "Only open the door if the player has the key.",
        ),
        B::IfElse { .. } => (
            "If else",
            "Runs the first blocks when the condition is true, the second when it isn't.",
            "Say \"You win\" or \"Try again\".",
        ),
        B::StopScript => (
            "Stop this script",
            "Ends the event's blocks here; nothing after it runs this time.",
            "Stop when the game is already over.",
        ),
        B::DestroyScript => (
            "Destroy / stop script",
            "Disconnects all script-tracked event connections and destroys this script (script:Destroy()).",
            "Shut down a one-time intro script permanently.",
        ),
        B::ForRange { .. } => (
            "For loop (range)",
            "Counts from Start to End by Step, running Loop Body each time and exposing Index.",
            "Spawn 5 pillars spaced along a bridge.",
        ),
        B::ForEachInList { .. } => (
            "For each in list",
            "Runs Loop Body once for each item in a list (ipairs), exposing Item and Index.",
            "Print every name in a players list.",
        ),
        B::ForEachTagged { .. } => (
            "For each tagged",
            "Runs Loop Body once for each Instance with the tag, exposing Instance and Index.",
            "Turn off every light tagged \"HallwayLight\".",
        ),
        B::Sequence { .. } => (
            "Sequence",
            "Runs each output branch (Then 0, Then 1, ...) in order.",
            "Split setup steps into neat parallel-looking branches.",
        ),
        B::CooldownGate { .. } => (
            "Do once / cooldown gate",
            "Only lets execution pass once (Cooldown = 0) or at most once every Cooldown seconds.",
            "Limit a dash ability to once every 2 seconds.",
        ),
        B::SpawnAsync { .. } => (
            "Spawn / delay (async)",
            "Starts Async Body on a new thread (immediately or after Delay seconds) without pausing the blocks after it.",
            "Fade a notification out after 3 seconds while gameplay continues.",
        ),
        B::ForEachChild { .. } => (
            "For each child",
            "Runs the blocks inside once for each child of the object, with it in the variable.",
            "Color every part in a Model.",
        ),
        B::ForEachPartInRadius { .. } => (
            "For each part nearby",
            "Runs the blocks inside once for each part within the radius of a point, with it in the variable.",
            "Knock back everything near an explosion.",
        ),
        B::ForEachPartTouching { .. } => (
            "For each part touching",
            "Runs the blocks inside once for each part overlapping the object, such as a trigger zone.",
            "Count the players standing on a pad.",
        ),
        B::WaitForChild { .. } => (
            "Wait for child",
            "Pauses until the object has a child with that name.",
            "Wait for the character's Avatar.",
        ),
        B::DestroyAfter { .. } => (
            "Destroy after",
            "Removes the object after some seconds, without waiting for it.",
            "Clear a spent bullet after 5 seconds.",
        ),
        // Motion.
        B::MoveTo { .. } => (
            "Move to",
            "Puts the object at a position.",
            "Send the player back to the start.",
        ),
        B::MoveBy { .. } => (
            "Move by",
            "Moves the object by an offset from where it is.",
            "Lift a door 10 units.",
        ),
        B::LookAt { .. } => (
            "Look at",
            "Turns the object to face a position.",
            "Make a turret face the player.",
        ),
        B::MoveForward { .. } => (
            "Move forward",
            "Moves the object along the way it faces.",
            "Drive a car forward a little each frame.",
        ),
        B::TurnTo { .. } => (
            "Turn to",
            "Sets which way the object faces, in degrees around each axis.",
            "Stand a fallen sign back up.",
        ),
        B::TurnBy { .. } => (
            "Turn by",
            "Turns the object by some degrees in Local or World space using Transform rotation.",
            "Spin a coin a few degrees each frame.",
        ),
        B::SlideTo { .. } => (
            "Slide to",
            "Smoothly glides the object to a position over a duration using TweenService.",
            "Slide a door open over 1 second.",
        ),
        B::RotateTo { .. } => (
            "Rotate to",
            "Smoothly rotates the object to a target orientation over a duration using TweenService.",
            "Swing a gate open 90 degrees over 0.8 seconds.",
        ),
        B::SetGravity { .. } => (
            "Set gravity",
            "Scales gravity on a part with a VectorForce (0 = zero-G anti-gravity, 1 = normal).",
            "Make a crate float in zero gravity.",
        ),
        B::SetAngularVelocity { .. } => (
            "Set angular velocity",
            "Sets how fast the part spins around each axis in radians per second.",
            "Spin a propeller at 10 rad/s around Y.",
        ),
        B::LaunchPart { .. } => (
            "Launch part",
            "Sets a part's velocity along a direction at the given speed.",
            "Launch a ball forward along LookVector at 60 units/s.",
        ),
        B::SetAnchored { .. } => (
            "Set anchored",
            "Anchored parts stay where they are; unanchored ones fall and are pushed by physics.",
            "Drop a bridge when its switch is pressed.",
        ),
        B::PushWithForce { .. } => (
            "Push",
            "Gives the part a push (an impulse): heavier parts move less.",
            "A jump pad that launches whoever steps on it.",
        ),
        B::SetPartVelocity { .. } => (
            "Set velocity",
            "Sets how fast the part moves, whatever its mass.",
            "Throw a ball at a set speed.",
        ),
        B::SetFriction { .. } => (
            "Set friction",
            "Sets how much the part grips what it slides on, keeping its other physical properties.",
            "Make a floor icy.",
        ),
        // Looks.
        B::SetColor { .. } => (
            "Set color",
            "Sets the object's color.",
            "Turn a light green when a level is done.",
        ),
        B::SetText { .. } => (
            "Set text",
            "Sets the text a label, button or text box shows.",
            "Show the score.",
        ),
        B::Show { .. } => (
            "Show",
            "Makes the object or UI element visible.",
            "Show the pause menu.",
        ),
        B::Hide { .. } => (
            "Hide",
            "Makes the object or UI element invisible.",
            "Hide a collected coin.",
        ),
        B::ShowPage { .. } => (
            "Show page",
            "Turns a PageLayout to one of its pages.",
            "Go to the Settings page of a menu.",
        ),
        B::ScrollTo { .. } => (
            "Scroll to",
            "Scrolls a ScrollPanel to a place, in pixels.",
            "Scroll a list back to the top.",
        ),
        B::SetValue { .. } => (
            "Set value",
            "Sets a Slider, Toggle, Dropdown or ProgressBar, which also fires its value change.",
            "Fill a health bar.",
        ),
        B::SetProperty { .. } => (
            "Set property",
            "Sets any property of an object by its name.",
            "Set a part's Transparency to 0.5.",
        ),
        B::SetAttribute { .. } => (
            "Set attribute",
            "Gives an object an attribute (your own named value: a number, text, true or false, a Vector3, a color...) or changes it. Setting nil removes it.",
            "Give a coin a Value of 10.",
        ),
        // Characters and agents.
        B::SetDestination { .. } => (
            "Walk to",
            "Walks a NavigationAgent to a position, finding its way around walls.",
            "Send a guard to the alarm.",
        ),
        B::FollowTarget { .. } => (
            "Follow target",
            "Directs a NavigationAgent to chase a target object's current position.",
            "Chase the player's character.",
        ),
        B::StopAgent { .. } => (
            "Stop agent",
            "Stops a NavigationAgent where it stands.",
            "Freeze a guard when a cutscene begins.",
        ),
        B::SitInSeat { .. } => (
            "Sit in seat",
            "Sits a character controller in the Seat (`seat:Sit(controller)`).",
            "Put the player into the driver's seat.",
        ),
        B::LeaveSeat { .. } => (
            "Leave seat",
            "Stands the character up from its seat.",
            "Throw the driver out of a crashed car.",
        ),
        B::SetVelocity { .. } => (
            "Set agent velocity",
            "Moves a NavigationAgent straight at a velocity, with no path. Zero stops it.",
            "Make a pet dash ahead.",
        ),
        B::ControlSpline { .. } => (
            "Control spline",
            "Starts, stops, or reverses a SplineFollower.",
            "Reverse a moving platform when a switch is flipped.",
        ),
        B::SetSplineSpeed { .. } => (
            "Set spline speed",
            "Sets how fast a SplineFollower moves along its curve, in units per second.",
            "Speed up a train to 25 units/s.",
        ),
        // Saving and levels.
        B::SaveSlot { .. } => (
            "Save game",
            "Writes a save slot: player data, the world, the active checkpoint and settings.",
            "Save when the player reaches a camp.",
        ),
        B::LoadSlot { .. } => (
            "Load game",
            "Puts the game back as the save slot was saved.",
            "A Continue button.",
        ),
        B::DeleteSlot { .. } => (
            "Delete save slot",
            "Removes the saved data stored in a save slot.",
            "Reset slot 1 from a New Game button.",
        ),
        B::ForEachRow { .. } => (
            "For each row",
            "Runs the blocks inside once for every row in a DataTable. Outputs Row and Index.",
            "Spawn a shop item for every row in the Items table.",
        ),
        B::SetCheckpoint { .. } => (
            "Set checkpoint",
            "Makes the Checkpoint the active one, capturing the game there.",
            "A flag the player touches halfway through.",
        ),
        B::RestoreCheckpoint => (
            "Back to checkpoint",
            "Returns to the active checkpoint, with the player standing on it.",
            "Respawn after falling into a pit.",
        ),
        B::LoadLevel { .. } => (
            "Load level",
            "Replaces the level with another, with characters at a spawn there.",
            "Go to level 2 through a portal.",
        ),
        B::AddLevel { .. } => (
            "Add level",
            "Copies a level into the world beside the current one.",
            "Load the next room before the player gets there.",
        ),
        B::RemoveLevel { .. } => (
            "Remove level",
            "Takes an added level out again.",
            "Unload a room the player has left.",
        ),
        // Multiplayer.
        B::HostGame { .. } => (
            "Host game",
            "Hosts the game so other players can join.",
            "A Host button on the main menu.",
        ),
        B::JoinGame { .. } => (
            "Join game",
            "Joins a game someone else is hosting.",
            "A Join button with an address box.",
        ),
        B::LeaveGame => (
            "Leave game",
            "Leaves the game joined, or stops hosting.",
            "A Quit to Menu button.",
        ),
        B::InviteSteamFriends => (
            "Invite Steam friends",
            "Opens Steam's overlay to invite friends to the game this device hosts or joined. Works when the game runs on Steam.",
            "An Invite Friends button in the pause menu.",
        ),
        B::SetNetworkOwner { .. } => (
            "Set network owner",
            "Lets one player (or the server) simulate the part's physics.",
            "Let the driver simulate their car so it feels instant.",
        ),
        B::SetNetworkOwnershipAuto { .. } => (
            "Network owner: automatic",
            "Lets the engine pick who simulates the part: the nearest player.",
            "Hand a car back when its driver gets out.",
        ),
        B::KickPlayer { .. } => (
            "Kick player",
            "Takes a player out of the game, telling them why.",
            "Remove a player the host votes out.",
        ),
        B::RequestStreamAround { .. } => (
            "Stream around",
            "Loads the world around a position for a player, and waits for it.",
            "Load the arena before teleporting a player there.",
        ),
        B::SendChatMessage { .. } => (
            "Send chat message",
            "Sends text to the chat as this player. ClientScripts only.",
            "A quick-chat \"Good game!\" button.",
        ),
        B::ShowSystemMessage { .. } => (
            "Show system message",
            "Shows text in the chat as the game's own message.",
            "Announce \"Round 2 begins\".",
        ),
        B::SetLayerActive { .. } => (
            "Set layer active",
            "Switches a data layer on or off: off sets everything tagged with it aside, on puts it back where it was. Scripts only.",
            "Switch to the Night layer when the sun sets.",
        ),
        // Camera and world.
        B::SetCameraType { .. } => (
            "Set camera type",
            "Scriptable leaves the camera to scripts; Custom gives it back to the player's controller.",
            "Take the camera for a cutscene.",
        ),
        B::PointCameraAt { .. } => (
            "Point camera at",
            "Turns the camera to look at a position from where it is.",
            "Look at a boss as it appears.",
        ),
        B::ShakeCamera { .. } => (
            "Shake camera",
            "Shakes the camera for some seconds.",
            "Shake on an explosion.",
        ),
        B::SpawnDecal { .. } => (
            "Spawn decal",
            "Lays a picture on a surface, which fades out after some seconds.",
            "Leave a scorch mark where a rocket hit.",
        ),
        B::SetLanguage { .. } => (
            "Set language",
            "Sets the language the game's translated text shows in.",
            "A language picker in Settings.",
        ),
        B::SetToneMapping { .. } => (
            "Set tone mapping",
            "Sets how the picture's brightness is mapped to the screen.",
            "A filmic look for a cutscene.",
        ),
        B::SetClockTime { .. } => (
            "Set time of day",
            "Sets the time of day, which moves the sun and moon.",
            "Make it night when the boss arrives.",
        ),
        B::SetAtmosphere { .. } => (
            "Set atmosphere",
            "Sets one of the Atmosphere's numbers, such as its density (fog), optionally smoothly over a duration.",
            "Thicken the fog in a swamp.",
        ),
        B::ApplyWeatherPreset { .. } => (
            "Apply weather preset",
            "Sets the Weather to one of the Weather inspector's presets (Rain, Storm, Blizzard...), easing in over the preset's own time or a duration you give.",
            "Start a storm when the boss appears.",
        ),
        B::TransitionEnvironment { .. } => (
            "Change environment",
            "Moves the sky, clouds and weather to an environment preset (built in, such as Storm or SnowNight, or the project's own), at once or over some seconds.",
            "Fade to evening as the level ends.",
        ),
        B::ShapeTerrain { .. } => (
            "Shape terrain",
            "Raises, lowers, smooths or flattens the ground round a position, like a stroke of the Terrain Studio's brush. Raise and Lower take units; Flatten takes a height.",
            "Blow a crater where a rocket lands.",
        ),
        B::EditTerrainArea { .. } => (
            "Edit terrain area",
            "Cuts or fills holes, removes water, paint or painted plants round a position on the ground.",
            "Open a cave mouth when a switch is pulled.",
        ),
        B::ToggleVisibility { .. } => (
            "Toggle visibility",
            "Flips a UI element's Visible flag or switches a Part between solid and invisible.",
            "Toggle a pause menu or hidden bridge.",
        ),
        B::SetTransparency { .. } => (
            "Set transparency",
            "Sets transparency (0 = solid, 1 = invisible), auto-detecting Parts, Text, Images, and Frames.",
            "Make a forcefield half see-through (0.5).",
        ),
        B::SetMaterial { .. } => (
            "Set material",
            "Changes a Part's surface material (Plastic, Metal, Neon, Glass, Ice, etc.).",
            "Turn a block Neon when activated.",
        ),
        B::EmitParticles { .. } => (
            "Emit particles",
            "Triggers an immediate burst of particles from a ParticleEmitter, even when Enabled is false.",
            "Emit 30 sparks on impact.",
        ),
        B::SetEffectEnabled { .. } => (
            "Set effect enabled",
            "Turns a ParticleEmitter, Light, or post-processing effect on or off.",
            "Switch a torch's PointLight and fire emitter on.",
        ),
        B::SetLightingProperty { .. } => (
            "Set lighting property",
            "Sets a property on Lighting such as Exposure, FogStart, FogEnd, or ShadowsEnabled.",
            "Increase Exposure when stepping outdoors.",
        ),
        B::SetPostProcessing { .. } => (
            "Set post-processing",
            "Sets a property on a post-processing effect (Bloom, ColorCorrection, DepthOfField, Vignette, etc.) inside Lighting.",
            "Boost VignetteEffect Intensity when health is low.",
        ),
        B::TweenProperty { .. } => (
            "Tween property",
            "Smoothly animates any property of an object over a duration with an easing style.",
            "Smoothly tween a Light's Brightness to 4 over 1 second.",
        ),
        B::SetImage { .. } => (
            "Set image",
            "Sets the image/texture path of an Image, Decal, ProjectedDecal, or ParticleEmitter.",
            "Swap an inventory icon's Image.",
        ),
        B::SetGraphicsQuality { .. } => (
            "Set graphics quality",
            "Sets the player's graphics quality preset.",
            "A Low / Medium / High picker.",
        ),
        B::SetGraphicsOption { .. } => (
            "Set graphics option",
            "Sets one graphics setting, or puts it back to its preset's.",
            "Turn shadows off in a menu.",
        ),
        B::SetGraphicsNumber { .. } => (
            "Set graphics number",
            "Sets a numeric graphics setting, such as render scale.",
            "A field-of-view slider.",
        ),
        // Sound.
        B::PlaySound { .. } => (
            "Play sound",
            "Plays the Sound from the start, with optional pitch and wait-until-done.",
            "A coin pickup sound.",
        ),
        B::PlaySoundAtPosition { .. } => (
            "Play sound at position",
            "Clones a Sound to play a one-shot spatial sound at a 3D world position and destroys it when done.",
            "Play an explosion sound at the blast center.",
        ),
        B::StopSound { .. } => ("Stop sound", "Stops the Sound.", "Stop the alarm."),
        B::PauseSound { .. } => (
            "Pause sound",
            "Pauses the Sound where it is.",
            "Pause the music on the pause menu.",
        ),
        B::ResumeSound { .. } => (
            "Resume sound",
            "Plays a paused Sound on from where it stopped.",
            "Unpause the music.",
        ),
        B::SetVolume { .. } => (
            "Set volume",
            "Sets how loud the Sound plays.",
            "Turn the music down during dialogue.",
        ),
        B::FadeVolume { .. } => (
            "Fade volume",
            "Smoothly tweens a Sound's Volume to a target level over a duration.",
            "Fade background music out over 2 seconds.",
        ),
        B::SetSoundPitch { .. } => (
            "Set sound pitch / speed",
            "Sets a Sound's PlaybackSpeed (1 is normal, 2 is twice as fast / higher pitch).",
            "Pitch up a combo sound on each hit.",
        ),
        B::SetSoundLooping { .. } => (
            "Set sound looping",
            "Sets whether a Sound repeats automatically until stopped.",
            "Loop ambient wind while outdoors.",
        ),
        B::SetSoundTime { .. } => (
            "Set sound time / seek",
            "Seeks a Sound's playback position to a time in seconds.",
            "Jump to 30 seconds into a music track.",
        ),
        // Animation.
        B::SetAnimatorBool { .. } => (
            "Set animator true/false",
            "Sets a true-or-false parameter of the Animator's state machine.",
            "Set \"Crouching\" while a key is held.",
        ),
        B::SetAnimatorNumber { .. } => (
            "Set animator number",
            "Sets a number parameter of the Animator's state machine.",
            "Set \"Speed\" from how fast the character moves.",
        ),
        B::SetAnimatorTrigger { .. } => (
            "Fire animator trigger",
            "Fires a trigger of the Animator's state machine, once.",
            "Fire \"Jump\".",
        ),
        B::ResetAnimatorTrigger { .. } => (
            "Reset animator trigger",
            "Clears a trigger that hasn't been used yet.",
            "Cancel a queued attack.",
        ),
        B::PlayAnimatorState { .. } => (
            "Play animator state",
            "Moves the Animator's state machine straight to a state.",
            "Jump to \"Dead\".",
        ),
        B::SetAnimatorLayerWeight { .. } => (
            "Set layer weight",
            "Fades how much a state machine layer counts over some seconds.",
            "Blend in an aiming layer.",
        ),
        B::PlayAnimation { .. } => (
            "Play animation",
            "Loads an Animation on the Animator and plays it.",
            "Wave when the player says hello.",
        ),
        B::PlayCutscene { .. } => (
            "Play cutscene",
            "Plays a Sequence: its camera, keys, sounds and subtitles.",
            "Play the intro when the game starts.",
        ),
        B::PlaceOnSpline { .. } => (
            "Place on spline",
            "Puts an object some distance along a Spline, facing along it.",
            "Move a cart along a track.",
        ),
        B::Patrol { .. } => (
            "Patrol",
            "Has a NavigationAgent walk a Spline's points in order.",
            "A guard walking its rounds.",
        ),
        B::Tween { .. } => (
            "Tween",
            "Moves one property smoothly to a value over some seconds, eased.",
            "Slide a door open over 1 second.",
        ),
        B::SlideIn { .. } => (
            "Slide in",
            "Slides a UI element in from past an edge to where it is.",
            "Slide a menu in from the left.",
        ),
        B::FadeIn { .. } => (
            "Fade in",
            "Fades a UI element's background in.",
            "Fade in a dialog box.",
        ),
        B::FadeOut { .. } => (
            "Fade out",
            "Fades a UI element's background out.",
            "Fade a hint away.",
        ),
        // Variables and objects.
        B::SetVariable { .. } => (
            "Set variable",
            "Keeps a value under a name, to use later.",
            "Set score to 0.",
        ),
        B::ChangeVariable { .. } => (
            "Change variable",
            "Adds to a number variable (a negative number takes away).",
            "Add 1 to score for each coin.",
        ),
        B::ListCreate { .. } => (
            "Create list",
            "Creates or resets a list variable with optional starting items.",
            "Keep an inventory list of collected items.",
        ),
        B::ListAdd { .. } => (
            "Add to list",
            "Appends a value to the end of a list.",
            "Add a new enemy to the active enemies list.",
        ),
        B::ListInsert { .. } => (
            "Insert in list",
            "Inserts a value into a list at a 1-based position.",
            "Insert a priority target at position 1.",
        ),
        B::ListRemoveIndex { .. } => (
            "Remove index from list",
            "Removes the item at a 1-based position from a list.",
            "Remove the first item from a queue.",
        ),
        B::ListRemoveValue { .. } => (
            "Remove value from list",
            "Removes the first matching value found in a list.",
            "Remove a key from the player's inventory.",
        ),
        B::ListClear { .. } => (
            "Clear list",
            "Removes every item from a list.",
            "Reset the round's active targets.",
        ),
        B::Print { .. } => (
            "Print",
            "Writes a value to the Output panel, to see what's happening.",
            "Print the player's health while testing.",
        ),
        B::Destroy { .. } => (
            "Destroy",
            "Removes the object and everything in it from the game.",
            "Remove a collected coin.",
        ),
        B::CloneInto { .. } => (
            "Clone into",
            "Copies the object and puts the copy somewhere.",
            "Spawn enemies from a template in ServerStorage.",
        ),
        B::FireEvent { .. } => (
            "Fire event",
            "Fires a ScriptEvent, running every script listening to it.",
            "Tell every door that the alarm went off.",
        ),
        // Lua as blocks.
        B::Comment { .. } => (
            "Comment",
            "A note for people reading the script. It doesn't run.",
            "",
        ),
        B::Local { .. } => (
            "Local",
            "Makes new names in this part of the script and gives them values (local).",
            "local speed = 16",
        ),
        B::Assign { .. } => (
            "Set",
            "Gives existing names or properties new values.",
            "part.Transparency = 1",
        ),
        B::CompoundAssign { .. } => (
            "Change by",
            "Changes a value with an operator, such as adding to it (+=).",
            "score += 10",
        ),
        B::CallFunction { .. } => (
            "Call function",
            "Calls a function with some values.",
            "print(\"hi\")",
        ),
        B::CallMethod { .. } => (
            "Call method",
            "Calls a method on an object (object:method).",
            "part:Destroy()",
        ),
        B::DefineFunction { .. } => (
            "Define function",
            "Makes a function: named blocks to run from elsewhere with some values.",
            "A function that heals a player by an amount.",
        ),
        B::While { .. } => (
            "While",
            "Runs the blocks inside again and again while the condition is true.",
            "while alive do ... end",
        ),
        B::RepeatLoop { .. } => (
            "Repeat until (Lua)",
            "Runs the blocks inside, then again until the condition is true.",
            "repeat ... until done",
        ),
        B::NumericFor { .. } => (
            "For",
            "Counts from a number to another, running the blocks inside with each.",
            "for i = 1, 10 do ... end",
        ),
        B::GenericFor { .. } => (
            "For in",
            "Runs the blocks inside once for each item a list or table gives.",
            "for _, part in parts do ... end",
        ),
        B::DoBlock { .. } => (
            "Do",
            "Groups blocks so the names made inside stay inside.",
            "",
        ),
        B::Break => (
            "Break",
            "Leaves the loop it's in at once.",
            "Stop searching once found.",
        ),
        B::Continue => (
            "Continue",
            "Skips to the next turn of the loop it's in.",
            "Skip parts that are anchored.",
        ),
        B::Return { .. } => (
            "Return",
            "Ends the function, giving back values.",
            "return total",
        ),
        B::WhenAnimationFinished { .. } => (
            "When animation finishes",
            "Runs when a loaded animation finishes playing on the Animator.",
            "Re-enable attacks after a swing animation ends.",
        ),
        B::StopAnimation { .. } => (
            "Stop animation",
            "Stops one playing animation (or all animations) on an Animator, with an optional fade-out.",
            "Stop an emote when the player starts walking.",
        ),
        B::SetAnimatorSpeed { .. } => (
            "Set animator speed",
            "Scales how fast an Animator plays (1 is normal, 0 pauses, 2 is double speed).",
            "Slow down a boss's animations during slow motion.",
        ),
        B::SetIkTarget { .. } => (
            "Set IK target",
            "Points an IKControl at a target instance (and optionally sets its blend weight).",
            "Make a character's hand reach for a lever.",
        ),
        B::SetRagdollEnabled { .. } => (
            "Set ragdoll enabled",
            "Turns physics ragdoll on or off for a Ragdoll instance.",
            "Enable ragdoll when an enemy is knocked out.",
        ),
        B::PauseCutscene { .. } => (
            "Pause cutscene",
            "Pauses a playing Sequence where it is; Resume Cutscene continues from there.",
            "Pause the intro cutscene when the pause menu opens.",
        ),
        B::ResumeCutscene { .. } => (
            "Resume cutscene",
            "Resumes a paused Sequence from where it left off.",
            "Resume the intro cutscene when the player closes the menu.",
        ),
        B::StopCutscene { .. } => (
            "Stop cutscene",
            "Stops a Sequence and resets it to the start.",
            "Skip a cutscene when the player presses Space.",
        ),
        B::SlideOut { .. } => (
            "Slide out",
            "Slides a UI element off-screen toward an edge and hides it (Visible = false).",
            "Slide the pause menu out to the Left over 0.3 seconds.",
        ),
        B::TweenPivot { .. } => (
            "Tween model / pivot",
            "Smoothly moves a Model or BasePart's pivot to a target position or Transform.",
            "Slide a multi-part door Model open over 1 second.",
        ),
        B::PulseScale { .. } => (
            "Pulse / pop scale",
            "Briefly scales a BasePart or UI element up and reverses back to its original size.",
            "Pop a coin or button by 1.2x when clicked.",
        ),
        B::CancelTween { .. } => (
            "Cancel tween",
            "Cancels a running Tween where it is.",
            "Cancel a door tween if the player steps off the pad.",
        ),
    }
}

/// Title, description, example and what it gives back, of each reporter.
fn expression_words(
    expression: &Expression,
) -> (&'static str, &'static str, &'static str, &'static str) {
    use Expression as E;
    match expression {
        E::Number { .. } => ("Number", "A number typed in.", "", "a number"),
        E::Text { .. } => ("Text", "Text typed in.", "", "text"),
        E::Boolean { .. } => ("True / false", "true or false.", "", "true or false"),
        E::Vector3 { .. } => (
            "Vector3",
            "Three numbers: a position, an offset, a direction or a size.",
            "0, 10, 0 is 10 units up.",
            "a Vector3",
        ),
        E::Color3 { .. } => ("Color", "A color, from red, green and blue.", "", "a Color"),
        E::Variable { .. } => (
            "Variable",
            "The value kept under a name.",
            "",
            "the variable's value",
        ),
        E::Math { .. } => (
            "Math",
            "Adds, takes away, multiplies, divides or raises two numbers.",
            "score + 10",
            "a number",
        ),
        E::Function { .. } => (
            "Math function",
            "Rounds a number, or gives its absolute value, square root and so on.",
            "Round a timer to whole seconds.",
            "a number",
        ),
        E::Random { .. } => (
            "Random whole number",
            "A random whole number from the smallest to the largest, both included.",
            "Roll a die: 1 to 6.",
            "a whole number",
        ),
        E::RandomNumber { .. } => (
            "Random number",
            "Any random number from the smallest up to the largest.",
            "A random delay of 0.5 to 2 seconds.",
            "a number",
        ),
        E::Lerp { .. } => (
            "Blend",
            "The position or color some way from one to another (0 is the first, 1 the second).",
            "A color halfway between red and blue.",
            "a Vector3 or Color",
        ),
        E::Join { .. } => (
            "Join",
            "Two values as text, one after the other.",
            "\"Score: \" joined with score.",
            "text",
        ),
        E::Compare { .. } => (
            "Compare",
            "Whether two values are equal, or one is less or more than the other.",
            "health < 1",
            "true or false",
        ),
        E::Logic { .. } => (
            "And / or",
            "and: both are true. or: at least one is.",
            "has key and door is closed",
            "true or false",
        ),
        E::Not { .. } => (
            "Not",
            "true when the value is false, and false when it's true.",
            "",
            "true or false",
        ),
        E::Property { .. } => (
            "Property",
            "A property of an object, such as a part's Position.",
            "The door's Position.",
            "the property's value",
        ),
        E::Attribute { .. } => (
            "Attribute",
            "One of an object's attributes, by name; nil when it has none by that name.",
            "The coin's Value.",
            "the attribute's value, or nil",
        ),
        E::SoundProperty { .. } => (
            "Sound property",
            "Reads a property of a Sound (Playing, TimePosition, TimeLength, Volume, PlaybackSpeed, or Looped).",
            "Check if Music is Playing before starting it.",
            "boolean or number",
        ),
        E::Raycast { .. } => (
            "Raycast",
            "Casts a ray and returns the chosen hit property (Hit Part, Hit Position, Hit Normal, Distance, or full Result), or nil if nothing was hit.",
            "Find the ground position under the player.",
            "hit part, Vector3, number, or nil",
        ),
        E::RaycastIgnoring { .. } => (
            "Raycast ignoring",
            "A raycast that passes through an object and everything in it.",
            "Shoot without hitting your own character.",
            "a RaycastResult, or nil",
        ),
        E::TouchingPart => (
            "Touching part",
            "The part that touched, inside \"when touched\".",
            "Check if it belongs to a player.",
            "a part",
        ),
        E::TriggeringPlayer => (
            "Triggering player",
            "The Player who triggered the enclosing event (touched, prompt, click, command, seat, etc.).",
            "Give coins to the triggering player.",
            "a Player, or nil",
        ),
        E::CommandArgs => (
            "Command args",
            "The list of arguments passed to the enclosing \"when command run\" event.",
            "Read item 1 of command args.",
            "a list of values",
        ),
        E::DeltaTime => (
            "Delta time",
            "Seconds since the last frame or physics step, inside Every Frame / Before Physics.",
            "Move smoothly by speed * delta time.",
            "a number (seconds)",
        ),
        E::PartUnderMouse => (
            "Part under mouse",
            "The part under the mouse pointer. ClientScripts only.",
            "Pick a unit to select.",
            "a part, or nil",
        ),
        E::MouseHitPosition => (
            "Mouse hit position",
            "The 3D world position where the mouse ray hits. ClientScripts only.",
            "Place a turret where the player clicks.",
            "a Vector3",
        ),
        E::CameraPosition => (
            "Camera position",
            "The world position of the current camera. ClientScripts only.",
            "Cast a ray from the camera position.",
            "a Vector3",
        ),
        E::CameraLookDirection => (
            "Camera look direction",
            "The unit direction vector the current camera is facing. ClientScripts only.",
            "Shoot in the camera's look direction.",
            "a Vector3",
        ),
        E::NearestPlayerTo { .. } => (
            "Nearest player to",
            "Finds the Player whose character is closest to a position, or nil if none.",
            "Have a turret target the nearest player.",
            "a Player, or nil",
        ),
        E::PlayerOfPart { .. } => (
            "Player of part",
            "Returns the Player whose character owns the part, or nil if it is not a character part.",
            "Check if the touching part belongs to a player.",
            "a Player, or nil",
        ),
        E::PlayerIsAlive { .. } => (
            "Player is alive",
            "True when the player's character exists and its Health is above 0.",
            "Only deal damage while the player is alive.",
            "true or false",
        ),
        E::ParentOf { .. } => (
            "Parent of",
            "Returns the parent Instance of an object, or nil.",
            "Get the character model containing a touched part.",
            "an Instance, or nil",
        ),
        E::ChildOf { .. } => (
            "Child of",
            "Finds a direct child with the given name (`FindFirstChild`), or nil.",
            "Find \"Avatar\" inside a character.",
            "an Instance, or nil",
        ),
        E::HasTag { .. } => (
            "Has tag",
            "Returns true if the object has the given tag.",
            "Check if a touched part has tag \"Hazard\".",
            "true or false",
        ),
        E::GameTime => (
            "Game time",
            "Seconds elapsed since the game started (`workspace.DistributedGameTime`).",
            "Measure how long a race took.",
            "a number (seconds)",
        ),
        E::KeyDown { .. } => (
            "Key down",
            "Whether a key is held down now. ClientScripts only.",
            "Run while Shift is held.",
            "true or false",
        ),
        E::LayerActive { .. } => (
            "Layer is active",
            "Whether a data layer is on now.",
            "Only open the night market while Night is on.",
            "true or false",
        ),
        E::AnimatorBool { .. } => (
            "Animator true/false",
            "A true-or-false parameter of the Animator's state machine.",
            "",
            "true or false",
        ),
        E::AnimatorNumber { .. } => (
            "Animator number",
            "A number parameter of the Animator's state machine.",
            "",
            "a number",
        ),
        E::AnimatorLayerWeight { .. } => (
            "Layer weight",
            "How much a state machine layer counts now.",
            "",
            "a number, 0 to 1",
        ),
        E::IsA { .. } => (
            "Is a",
            "Whether an object is of a class, or one that comes from it.",
            "Only push parts: is a BasePart.",
            "true or false",
        ),
        E::IsStreamedIn { .. } => (
            "Is streamed in",
            "Whether an object is on this device now (world streaming).",
            "",
            "true or false",
        ),
        E::DataRow { .. } => (
            "Data table row",
            "A row of a data table, by its key. nil when there's none.",
            "The \"sword\" row of weapons.",
            "a row, or nil",
        ),
        E::SplinePosition { .. } => (
            "Point on spline",
            "The point some way along a Spline (0 its start, 1 its end).",
            "",
            "a Vector3",
        ),
        E::SplineClosestDistance { .. } => (
            "Distance along spline",
            "How far along a Spline its point nearest a position is.",
            "How far along the track a racer is.",
            "a number of units",
        ),
        E::DataValue { .. } => (
            "Row value",
            "A row's value in one column.",
            "The Damage of the sword row.",
            "the value in that column",
        ),
        E::Nil => ("nil", "Nothing: no value.", "", "nil"),
        E::Vararg => (
            "...",
            "The extra values a function was given.",
            "",
            "the values",
        ),
        E::Name { .. } => (
            "Name",
            "A name in the script, such as a variable or a service.",
            "",
            "its value",
        ),
        E::Field { .. } => (
            "Field",
            "A field of a value (object.name).",
            "",
            "the field's value",
        ),
        E::Index { .. } => (
            "Index",
            "An entry of a table by its key (object[key]).",
            "",
            "the entry",
        ),
        E::Call { .. } => (
            "Call",
            "Calls a function and gives what it returns.",
            "",
            "what it returns",
        ),
        E::MethodCall { .. } => (
            "Method call",
            "Calls a method on an object and gives what it returns.",
            "",
            "what it returns",
        ),
        E::Closure { .. } => (
            "Function",
            "A function made here, to pass to something else.",
            "",
            "a function",
        ),
        E::Table { .. } => (
            "Table",
            "A list or a table of values ({ ... }).",
            "",
            "a table",
        ),
        E::Binary { .. } => (
            "Operator",
            "Two values with an operator between them.",
            "",
            "the result",
        ),
        E::Unary { .. } => (
            "Operator",
            "A value with -, # (length) or not before it.",
            "",
            "the result",
        ),
        E::Paren { .. } => ("Brackets", "A value in brackets.", "", "the value"),
        E::Interpolated { .. } => (
            "Text with values",
            "Text with values written into it (`Score: {score}`).",
            "",
            "text",
        ),
        E::IfValue { .. } => (
            "If value",
            "One value or another, by a condition (if a then b else c).",
            "",
            "one of the values",
        ),
        E::Cast { .. } => (
            "Type cast",
            "A value with its type stated (Luau ::).",
            "",
            "the value",
        ),
        E::Code { .. } => (
            "Lua",
            "Lua that has no block of its own, kept word for word.",
            "",
            "its value",
        ),
        E::ObjectPath { .. } => (
            "Object",
            "An instance in the scene, picked by path.",
            "",
            "the object",
        ),
        E::BlockOutput { .. } => (
            "Block output",
            "A value produced by an earlier event or block (such as a clone or local).",
            "",
            "the output value",
        ),
        E::ListItem { .. } => (
            "Item of list",
            "Reads the item at a 1-based index in a list (list[index]).",
            "Get item 1 of inventory.",
            "the item",
        ),
        E::ListLength { .. } => (
            "Length of list",
            "Counts how many items are in a list (#list).",
            "Check how many enemies are left.",
            "a number",
        ),
        E::ListContains { .. } => (
            "List contains",
            "Checks whether a list contains a given value.",
            "Check if inventory contains \"Key\".",
            "true or false",
        ),
        E::MakeVector3 { .. } => (
            "Vector (x, y, z)",
            "Builds a 3D Vector3 from X, Y, and Z numbers or reporters.",
            "Vector (0, height, 0).",
            "a Vector3",
        ),
        E::VectorAxis { .. } => (
            "X / Y / Z of vector",
            "Reads the X, Y, or Z component of a Vector3.",
            "Y of Player's Position.",
            "a number",
        ),
        E::Distance { .. } => (
            "Distance between",
            "Distance in units between two 3D positions.",
            "Distance from Enemy to Player.",
            "a number",
        ),
        E::Direction { .. } => (
            "Direction from A to B",
            "Unit direction Vector3 pointing from A toward B.",
            "Direction from Turret to Target.",
            "a unit Vector3",
        ),
        E::Magnitude { .. } => (
            "Magnitude of vector",
            "Length of a Vector3 (e.g. speed from velocity).",
            "Magnitude of Ball's Velocity.",
            "a number",
        ),
        E::Clamp { .. } => (
            "Clamp",
            "Keeps a number between a minimum and maximum.",
            "Clamp health between 0 and 100.",
            "a number",
        ),
        E::MinMax { .. } => (
            "Min / max",
            "Returns the smaller (min) or larger (max) of two numbers.",
            "max of score and highScore.",
            "a number",
        ),
        E::StringLength { .. } => (
            "Length of text",
            "Number of characters in a string.",
            "Check if a player's name is at least 3 characters.",
            "a number",
        ),
        E::StringContains { .. } => (
            "Text contains",
            "True when the first text contains the second text.",
            "Check if chat message contains \"!help\".",
            "true or false",
        ),
        E::FormatNumber { .. } => (
            "Format number",
            "Formats a number to a fixed number of decimal places as text.",
            "Format timer to 1 decimal place: \"12.5\".",
            "text",
        ),
        E::MakeColorRgb { .. } => (
            "Color from RGB",
            "Builds a Color from red, green, and blue values (0–255).",
            "rgb(255, 128, 0) for orange.",
            "a Color",
        ),
        E::MakeColorHsv { .. } => (
            "Color from HSV",
            "Builds a Color from hue, saturation, and value (0–1).",
            "Cycle hue over time for a rainbow glow.",
            "a Color",
        ),
        E::AnimatorNewState => (
            "New state",
            "The state the Animator just entered, inside When State Changes.",
            "Play a sound when New State is \"Jump\".",
            "text",
        ),
        E::AnimatorPreviousState => (
            "Previous state",
            "The state the Animator just left, inside When State Changes.",
            "Check if Previous State was \"Fall\".",
            "text",
        ),
        E::AnimationEventName => (
            "Event name",
            "The animation event marker name, inside When Reaches Event.",
            "Match Event Name when listening for Any Event.",
            "text",
        ),
        E::ConnectionFailureReason => (
            "Failure reason",
            "The reason text explaining why a connection failed, inside When Connection Fails.",
            "Display Failure Reason on an error banner.",
            "text",
        ),
        E::ChangedLayerName => (
            "Layer name",
            "The name of the data layer that changed, inside When Layer Changes.",
            "Log which layer toggled when listening for Any layer.",
            "text",
        ),
        E::ChangedLayerActive => (
            "Layer is active",
            "True if the changed data layer is now active, inside When Layer Changes.",
            "Switch music on or off based on Layer is active.",
            "true or false",
        ),
        E::ChatMessageText => (
            "Chat message",
            "The text of the incoming chat message, inside When Chat Message Received.",
            "Check if Chat message contains \"!help\".",
            "text",
        ),
        E::ChatMessageSender => (
            "Chat sender",
            "The Player who sent the incoming chat message (or nil for system messages), inside When Chat Message Received.",
            "Reward the Chat sender when they solve a riddle.",
            "a Player",
        ),
        E::IsHost => (
            "Is host",
            "True when this device is hosting the multiplayer game.",
            "Show host-only controls when Is host is true.",
            "true or false",
        ),
        E::IsConnected => (
            "Is connected",
            "True when this device is connected to a multiplayer game.",
            "Show a Disconnect button while Is connected is true.",
            "true or false",
        ),
        E::SlotExists { .. } => (
            "Save slot exists",
            "True when the given save slot has saved data on disk.",
            "Enable the Continue button only if save slot 1 exists.",
            "true or false",
        ),
        E::DataTableRowCount { .. } => (
            "Row count of table",
            "The number of rows in a DataTable.",
            "Show how many quests are in the Quests table.",
            "a number",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node_graph::NodeLibrary;
    use crate::{behavior_tree, dialogue, ui_graph};

    /// Every graph node says what it does, and its pins are listed.
    #[test]
    fn every_graph_node_has_words_and_its_pins() {
        let libraries: [&dyn NodeLibrary; 3] = [
            &ui_graph::UiNodes,
            &behavior_tree::BehaviorNodes,
            &dialogue::DialogueNodes,
        ];
        for library in libraries {
            for spec in library.specs() {
                let info = node_info(spec);
                assert!(!info.description.is_empty(), "{} says nothing", spec.kind);
                let typed = spec
                    .inputs
                    .iter()
                    .filter(|pin| pin.ty != PinType::Exec)
                    .count();
                assert_eq!(
                    info.inputs.len(),
                    typed + spec.fields.len(),
                    "{}",
                    spec.kind
                );
            }
        }
    }

    #[test]
    fn a_blocks_card_lists_its_inputs_but_not_its_stacks() {
        let info = block_info(&BlockKind::Repeat {
            count: Expression::Number { value: 3.0 },
            body: Vec::new(),
        });
        assert_eq!(info.title, "Repeat");
        assert_eq!(
            info.inputs,
            [("count".to_owned(), "how many times".to_owned())]
        );
        let info = expression_info(&Expression::Random {
            min: Box::new(Expression::Number { value: 1.0 }),
            max: Box::new(Expression::Number { value: 6.0 }),
        });
        assert_eq!(info.output.as_deref(), Some("a whole number"));
        assert_eq!(info.inputs.len(), 2);
    }
}
