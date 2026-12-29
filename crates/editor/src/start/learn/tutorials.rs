//! What the tutorials say. Each one is a single task that follows a sample
//! project in `crates/samples/projects/`; a test checks every sample still opens and plays.
//! Text between backticks is shown in the code font.

use super::pictures::Picture;
use crate::ribbon_tabs::BuiltInTab;
use crate::theme::icons;

/// One task, followed step by step in a sample project.
pub(in crate::start) struct Tutorial {
    pub(in crate::start) title: &'static str,
    pub(in crate::start) icon: &'static str,
    /// One sentence for its card.
    pub(in crate::start) summary: &'static str,
    /// The sample's folder in `crates/samples/projects/`.
    pub(in crate::start) sample: &'static str,
    /// The sample's name, as its `axcenity.json` has it.
    pub(in crate::start) sample_name: &'static str,
    pub(in crate::start) steps: &'static [Step],
    /// API Reference entries it uses, by full name (`Part.Touched`).
    pub(in crate::start) look_up: &'static [&'static str],
}

pub(in crate::start) struct Step {
    pub(in crate::start) title: &'static str,
    pub(in crate::start) text: &'static str,
    pub(in crate::start) picture: Option<Picture>,
}

/// How many tutorials, from the first, are listed under "Start here".
pub(in crate::start) const START_HERE: usize = 4;

const HOME_TOOLS: &[(&str, &str)] = &[
    (icons::CURSOR, "Select"),
    (icons::ARROWS_OUT_CARDINAL, "Move"),
    (icons::ARROWS_OUT, "Resize"),
    (icons::ARROW_CLOCKWISE, "Rotate"),
    (icons::CUBE, "Block"),
    (icons::SPHERE, "Sphere"),
    (icons::CYLINDER, "Cylinder"),
    (icons::TRIANGLE, "Wedge"),
];

const HOME_PLAY: &[(&str, &str)] = &[
    (icons::PLAY, "Play"),
    (icons::STOP, "Stop"),
    (icons::CURSOR, "Select"),
    (icons::ARROWS_OUT_CARDINAL, "Move"),
    (icons::ARROWS_OUT, "Resize"),
    (icons::ARROW_CLOCKWISE, "Rotate"),
];

const SCRIPT_BUTTONS: &[(&str, &str)] = &[
    (icons::FILE_CODE, "Script"),
    (icons::USER, "ClientScript"),
    (icons::PACKAGE, "ModuleScript"),
];

const ARCHITECTURE: &[(&str, &str)] = &[
    (icons::BLUEPRINT, "Floor Plan"),
    (icons::LINE_SEGMENTS, "Wall"),
    (icons::SQUARE, "Room"),
    (icons::DOOR, "Door"),
    (icons::FRAME_CORNERS, "Window"),
    (icons::LADDER, "Stairs"),
    (icons::HOUSE_LINE, "Roof"),
];

const NATURE: &[(&str, &str)] = &[(icons::TREE, "Nature"), (icons::TREE, "Tree Studio")];

const STUDIOS: &[(&str, &str)] = &[
    (icons::PERSON_SIMPLE_RUN, "Animation"),
    (icons::FILM_SLATE, "Sequencer"),
    (icons::USER_FOCUS, "Character Studio"),
];

pub(in crate::start) const TUTORIALS: &[Tutorial] = &[
    Tutorial {
        title: "Place and move a part",
        icon: icons::CUBE,
        summary: "Insert a block, then move, resize and rotate it with the handles.",
        sample: "part",
        sample_name: "Hello Part",
        steps: &[
            Step {
                title: "Open the sample",
                text: "Press Open sample above. The editor opens Hello Part, a red Block on \
                       a patch of terrain, and keeps this tutorial in Help > Learn so you can \
                       follow along.",
                picture: None,
            },
            Step {
                title: "Look around",
                text: "Hold the right mouse button and move the mouse to look. While holding \
                       it, W, A, S and D fly, and E and Q go up and down. The wheel zooms, \
                       and Shift+wheel changes how fast you fly.",
                picture: None,
            },
            Step {
                title: "Insert a block",
                text: "On the Create tab, press Block in the Parts group. A 4 by 1 by 2 part \
                       appears where the camera is looking and is selected: the Explorer \
                       highlights it and Properties shows its values.",
                picture: Some(Picture::Ribbon {
                    tab: BuiltInTab::Home,
                    buttons: HOME_TOOLS,
                    pressed: 4,
                }),
            },
            Step {
                title: "Move it",
                text: "Pick Move (2). Drag the red, green or blue arrow to slide the \
                       part along X, Y or Z, one unit at a time while Snap is on. You can \
                       also drag the part by its body to drop it onto another surface.",
                picture: Some(Picture::MoveHandles),
            },
            Step {
                title: "Resize and rotate it",
                text: "Resize (3) drags one face and keeps the opposite face still. \
                       Rotate (4) turns the part around a ring in 15° steps, and Transform \
                       (5) has all three. For exact values, type into its panel, or into \
                       `Position`, `Orientation` and `Size` under Part in Properties.",
                picture: None,
            },
            Step {
                title: "Undo and save",
                text: "Ctrl+Z undoes the last change (one drag is one step) and Ctrl+Y redoes \
                       it. Ctrl+S saves, and the `*` after the name in the title goes away. \
                       Saving changes the sample itself, so undo first if you want to keep \
                       it as it was.",
                picture: None,
            },
        ],
        look_up: &["Part", "Part.Position", "Part.Size", "Part.Anchored"],
    },
    Tutorial {
        title: "Run a script",
        icon: icons::CODE,
        summary: "Open a Lua script, write your own, and see what it prints.",
        sample: "script",
        sample_name: "Hello Script",
        steps: &[
            Step {
                title: "Find the scripts",
                text: "Open the sample. Scripts that run on the server live in \
                       ServerScripts in the Explorer. Hello Script has two: `build`, \
                       which moves the Block and makes a row of balls, and `greet`.",
                picture: Some(Picture::Tree {
                    title: "Explorer",
                    rows: &[
                        (0, icons::GLOBE_HEMISPHERE_WEST, "World"),
                        (1, icons::CUBE, "Floor"),
                        (1, icons::CUBE, "Block"),
                        (0, icons::HARD_DRIVES, "ServerScripts"),
                        (1, icons::FILE_CODE, "build"),
                        (1, icons::FILE_CODE, "greet"),
                    ],
                    selected: 5,
                }),
            },
            Step {
                title: "Open one",
                text: "Double-click `greet`. It opens in its own tab next to the Scene. You \
                       can drag the tab beside the Scene to see both at once.",
                picture: Some(Picture::Code {
                    file: "greet.server.lua",
                    code: "message = \"Hello from \" .. script.Name .. \"!\"\nprint(message)",
                }),
            },
            Step {
                title: "Make your own",
                text: "On the Code tab, press Script. The editor makes \
                       `scripts/Script.server.lua` with `print(\"Hello world!\")` in it and \
                       opens it.",
                picture: Some(Picture::Ribbon {
                    tab: BuiltInTab::Script,
                    buttons: SCRIPT_BUTTONS,
                    pressed: 0,
                }),
            },
            Step {
                title: "Change it",
                text: "Replace the line with the code below, then press Ctrl+S. The `●` on \
                       the tab goes away once it's saved.",
                picture: Some(Picture::Code {
                    file: "Script.server.lua",
                    code: "local block = workspace.Block\nblock.Color = Color.fromRGB(255, 200, 60)\nprint(\"Painted \" .. block.Name)",
                }),
            },
            Step {
                title: "Run it",
                text: "Scripts only run during Play, so press Play (F5). The Block turns \
                       yellow and the Console shows what each script printed. A mistake shows \
                       as a red line such as `Script.server.lua:2: ...`; click it to jump to \
                       that line. Press Stop (Shift+F5) when you're done.",
                picture: Some(Picture::Console(&[
                    "Painted Block",
                    "Built 5 balls",
                    "Hello from greet!",
                ])),
            },
        ],
        look_up: &["Instance.new", "Part.Color", "Color.fromRGB"],
    },
    Tutorial {
        title: "Press Play and Stop",
        icon: icons::PLAY,
        summary: "Run the game in the viewport, watch it, and go back to editing.",
        sample: "touched",
        sample_name: "Hello Touched",
        steps: &[
            Step {
                title: "Open the sample",
                text: "Hello Touched has a Floor, a Pad and a red Ball hanging above the pad. \
                       Its script, `pad`, waits for something to touch the pad.",
                picture: Some(Picture::Tree {
                    title: "Explorer",
                    rows: &[
                        (0, icons::GLOBE_HEMISPHERE_WEST, "World"),
                        (1, icons::CUBE, "Floor"),
                        (1, icons::CUBE, "Pad"),
                        (1, icons::SPHERE, "Ball"),
                        (0, icons::HARD_DRIVES, "ServerScripts"),
                        (1, icons::FILE_CODE, "pad"),
                    ],
                    selected: 2,
                }),
            },
            Step {
                title: "Press Play",
                text: "Press Play on the Create tab, or F5. The editor saves first, then runs \
                       the scripts and the physics in the viewport. The header shows Playing.",
                picture: Some(Picture::Ribbon {
                    tab: BuiltInTab::Home,
                    buttons: HOME_PLAY,
                    pressed: 0,
                }),
            },
            Step {
                title: "Watch it",
                text: "The Ball falls onto the Pad. Its `Touched` event fires, so the pad \
                       changes color and glows for half a second. Three seconds in, a blue \
                       ball drops; six seconds in, the script stops listening.",
                picture: Some(Picture::Touch),
            },
            Step {
                title: "Read the Console",
                text: "Everything the script prints appears in the Console under the \
                       viewport, as it happens.",
                picture: Some(Picture::Console(&[
                    "Ball touched the pad",
                    "BlueBall touched the pad",
                    "stopped listening for touches",
                ])),
            },
            Step {
                title: "Press Stop",
                text: "Press Stop or Shift+F5. The world goes back to exactly how it was \
                       before Play, so anything the game moved or made is gone and you can \
                       press Play again for a fresh run.",
                picture: Some(Picture::Flow(&[
                    (icons::PENCIL_SIMPLE, "Edit the world"),
                    (icons::PLAY, "Play runs scripts and physics"),
                    (icons::STOP, "Stop puts the world back"),
                ])),
            },
            Step {
                title: "Try a change",
                text: "Select the Ball, raise its `Position` Y in Properties, and press Play \
                       again. It falls from higher and lands later.",
                picture: None,
            },
        ],
        look_up: &["Part.Touched", "task.wait", "Part.Material"],
    },
    Tutorial {
        title: "Open a sample",
        icon: icons::FOLDER_OPEN,
        summary: "Open any sample project, look inside it, and run it.",
        sample: "physics",
        sample_name: "Hello Physics",
        steps: &[
            Step {
                title: "Where samples live",
                text: "Samples are in the engine's `crates/samples/projects` folder. Each one is an ordinary \
                       project folder: `axcenity.json` names it, `world.json` holds the \
                       world, and `scripts` holds its scripts.",
                picture: Some(Picture::Tree {
                    title: "Files",
                    rows: &[
                        (0, icons::FOLDER, "projects"),
                        (1, icons::FOLDER_OPEN, "physics"),
                        (2, icons::FILE, "axcenity.json"),
                        (2, icons::FILE, "world.json"),
                        (2, icons::FOLDER, "scripts"),
                        (3, icons::FILE_CODE, "drop.server.lua"),
                        (3, icons::FILE_CODE, "reset.server.lua"),
                    ],
                    selected: 1,
                }),
            },
            Step {
                title: "Open it",
                text: "Press Open sample above. For any other project, press Open Project on \
                       the Projects page (or File > Open Project... in the editor) and pick \
                       its folder.",
                picture: Some(Picture::StartScreen),
            },
            Step {
                title: "Look inside",
                text: "Click a part in the viewport or the Explorer to see it in Properties. \
                       Anchored parts stay where they are; the red Dropper starts anchored, \
                       hanging in the air.",
                picture: None,
            },
            Step {
                title: "Play it",
                text: "Press Play (F5). `drop` lets go of the Dropper, freezes it in mid-air, \
                       then lets it fall onto the tower.",
                picture: Some(Picture::Console(&[
                    "released the dropper",
                    "froze the dropper in mid-air",
                    "released it again",
                ])),
            },
            Step {
                title: "Find it again",
                text: "The sample is now under Recent projects on the Projects page, so one \
                       click opens it next time. File > Close Project goes back there.",
                picture: None,
            },
            Step {
                title: "Run it without the editor",
                text: "Every sample also runs in the player. From the engine's folder, run \
                       `cargo run -p axcenity-player -- crates/samples/projects/physics`.",
                picture: None,
            },
        ],
        look_up: &["Part.Anchored", "Part.CanCollide"],
    },
    Tutorial {
        title: "Build a room",
        icon: icons::BLUEPRINT,
        summary: "Draw walls from above, cut a door and a window, and put a roof on.",
        sample: "floor-plans",
        sample_name: "Hello Floor Plans",
        steps: &[
            Step {
                title: "Open the sample",
                text: "Press Open sample above. Hello Floor Plans is a house drawn as one \
                       floor plan: its walls, doors, windows, stairs and roof are all made from \
                       the plan, so changing the plan changes the house. Click a wall to see \
                       the plan drawn over the ground.",
                picture: Some(Picture::Tree {
                    title: "Explorer",
                    rows: &[
                        (0, icons::GLOBE_HEMISPHERE_WEST, "World"),
                        (1, icons::BLUEPRINT, "House"),
                        (2, icons::LINE_SEGMENTS, "Front"),
                        (2, icons::DOOR, "FrontDoor"),
                        (2, icons::SQUARE, "Living"),
                        (2, icons::LADDER, "Stairs"),
                    ],
                    selected: 1,
                }),
            },
            Step {
                title: "Start a plan",
                text: "Look at an empty patch of ground. On the Create tab, press Floor Plan \
                       in the Architecture group. An empty plan appears where you look, the \
                       Floor Plan panel shows at the top of the view, and the Wall tool is \
                       picked. The panel's Top button looks straight down, which makes \
                       drawing easier.",
                picture: Some(Picture::Ribbon {
                    tab: BuiltInTab::Home,
                    buttons: ARCHITECTURE,
                    pressed: 0,
                }),
            },
            Step {
                title: "Draw a room",
                text: "Pick Room and drag a rectangle on the ground: four walls, and the room \
                       inside them. To draw walls one at a time, pick Wall and click each \
                       corner; type a length such as `12` and press Enter to put the next \
                       corner exactly that far away. Enter, Escape or a double-click ends the \
                       run.",
                picture: Some(Picture::Ribbon {
                    tab: BuiltInTab::Home,
                    buttons: ARCHITECTURE,
                    pressed: 2,
                }),
            },
            Step {
                title: "Add a door and a window",
                text: "Pick Door and point at a wall: an outline shows where it will go. Click \
                       to cut it. The row of presets under the tools picks the kind of door. \
                       Window works the same way.",
                picture: Some(Picture::Ribbon {
                    tab: BuiltInTab::Home,
                    buttons: ARCHITECTURE,
                    pressed: 3,
                }),
            },
            Step {
                title: "Put a roof on",
                text: "With the plan selected, press Roof. Select the roof to pick Flat, Shed, \
                       Gable or Hip in the Floor Plan panel, and its pitch.",
                picture: None,
            },
            Step {
                title: "Change it",
                text: "Pick Select and drag a corner: every wall that meets there follows, and \
                       the doors, floors and roof are made again. With the plan selected, \
                       Properties shows its settings, such as Wall height and the walls' \
                       material. Each change is one step that Ctrl+Z undoes.",
                picture: None,
            },
        ],
        look_up: &[
            "FloorPlan",
            "FloorPlan.WallHeight",
            "PlanWall",
            "PlanOpening",
        ],
    },
    Tutorial {
        title: "Plant a tree",
        icon: icons::TREE,
        summary: "Insert a tree, shape it in Tree Studio, and plant more of its kind.",
        sample: "part",
        sample_name: "Hello Part",
        steps: &[
            Step {
                title: "Open the sample",
                text: "Press Open sample above. Hello Part has a patch of terrain to plant on.",
                picture: None,
            },
            Step {
                title: "Insert a tree",
                text: "Look at the ground where the tree should stand. On the World tab, open \
                       Nature in the Nature group and pick a species, such as Oak. The tree \
                       is grown and inserted where you look, and selected.",
                picture: Some(Picture::Ribbon {
                    tab: BuiltInTab::World,
                    buttons: NATURE,
                    pressed: 0,
                }),
            },
            Step {
                title: "Open Tree Studio",
                text: "With the tree selected, press Edit in Tree Studio in Properties (or \
                       Tree Studio in the Nature group). The tab shows the tree's recipe: its \
                       species, its size and trunk, its branches and its leaves, with a \
                       preview that grows as you change them.",
                picture: Some(Picture::Ribbon {
                    tab: BuiltInTab::World,
                    buttons: NATURE,
                    pressed: 1,
                }),
            },
            Step {
                title: "Shape it",
                text: "Drag Height to make it taller; the leaves keep the crown full. Under \
                       Branches, Natural growth grows the crown so that no two seeds are \
                       alike. The dice button grows another tree from the same recipe.",
                picture: None,
            },
            Step {
                title: "One recipe, every tree of its kind",
                text: "A recipe is a kind of tree, kept in `assets/trees/`. As you change it, \
                       every tree of that kind in the scene changes with it. To change only \
                       some, press Save as new and name the new kind: the selected trees \
                       switch to it.",
                picture: None,
            },
            Step {
                title: "Plant more",
                text: "Press Insert in Tree Studio to add another tree of this kind where the \
                       camera looks, then move it with Move (2) like any other part.",
                picture: None,
            },
        ],
        look_up: &["MeshPart"],
    },
    Tutorial {
        title: "Tweak a material",
        icon: icons::SPHERE,
        summary: "Pick a part's material, then change the material itself in the Material tab.",
        sample: "material-graph",
        sample_name: "Hello Material Graph",
        steps: &[
            Step {
                title: "Open the sample",
                text: "Press Open sample above. Hello Material Graph has two walls, each drawn \
                       with a material file from `assets/materials`: MossyWall with \
                       MossyStone and AutumnWall with AutumnStone.",
                picture: Some(Picture::Tree {
                    title: "Explorer",
                    rows: &[
                        (0, icons::GLOBE_HEMISPHERE_WEST, "World"),
                        (1, icons::CUBE, "Floor"),
                        (1, icons::CUBE, "MossyWall"),
                        (1, icons::CUBE, "AutumnWall"),
                    ],
                    selected: 2,
                }),
            },
            Step {
                title: "Pick a material",
                text: "Select MossyWall. The Material row in Properties lists the project's \
                       material files first, then the built-in materials. Pick Brick, then \
                       pick MossyStone again. Each pick is one step that Ctrl+Z undoes.",
                picture: None,
            },
            Step {
                title: "Open its file",
                text: "Press the pencil beside the Material row. MossyStone opens in the \
                       Material tab, with a preview of it on a sphere.",
                picture: None,
            },
            Step {
                title: "Change it",
                text: "In the tab's Values view, change the color or the roughness. Every part \
                       that uses MossyStone changes as you drag, in the viewport and in Play. \
                       Values the file doesn't set come from the material it builds on, shown \
                       dimmed.",
                picture: None,
            },
            Step {
                title: "Undo in the right place",
                text: "The menu bar now shows Material next to an undo arrow: Ctrl+Z undoes \
                       the material's last change, wherever the mouse is. Click the Scene or \
                       the Explorer and it says Scene again.",
                picture: None,
            },
            Step {
                title: "Make your own",
                text: "Pick New material in the Material tab's list. Select a part and press \
                       Apply to selected parts. Ctrl+S saves the material with the project.",
                picture: None,
            },
        ],
        look_up: &["Part.Material", "Part.MaterialVariant"],
    },
    Tutorial {
        title: "Animate a part",
        icon: icons::PERSON_SIMPLE_RUN,
        summary: "Key a block rising and turning, preview it, and play it in the game.",
        sample: "part",
        sample_name: "Hello Part",
        steps: &[
            Step {
                title: "Open the Animation tab",
                text: "Open the sample, then on the Animate tab press Animation in the Studios \
                       group. The tab opens beside the Scene and follows what is selected.",
                picture: Some(Picture::Ribbon {
                    tab: BuiltInTab::Animate,
                    buttons: STUDIOS,
                    pressed: 0,
                }),
            },
            Step {
                title: "Animate the Block",
                text: "Select the Block and press Animate Block in the tab. That gives it an \
                       Animator and a clip in one step, opens the clip and turns Auto Key on. \
                       The tab's preview shows a copy of the Block; the scene isn't changed.",
                picture: None,
            },
            Step {
                title: "Key the start",
                text: "With the playhead at 0 s, move the Block a little in the preview. Auto \
                       Key keys it there: the row above the timeline says so in red.",
                picture: None,
            },
            Step {
                title: "Key the end",
                text: "Click the timeline at 1 s, then move the Block up and turn it with Move \
                       (2) and Rotate (4). That's a second key. Press ▶ to watch it, and Loop \
                       to play it over and over.",
                picture: None,
            },
            Step {
                title: "Play it in the game",
                text: "Select the Animation inside the Block's Animator and tick `AutoPlay` in \
                       Properties. Press Play (F5): the Block rises and turns. Press Stop \
                       (Shift+F5) to go back to editing.",
                picture: None,
            },
        ],
        look_up: &["Animator", "Animation.AutoPlay"],
    },
    Tutorial {
        title: "Build with blocks",
        icon: icons::PUZZLE_PIECE,
        summary: "Snap a script together from blocks and see the Lua it becomes.",
        sample: "touched-blocks",
        sample_name: "Hello Touched (Blocks)",
        steps: &[
            Step {
                title: "Open the block script",
                text: "Open the sample and double-click `pad` in ServerScripts. It's \
                       the Hello Touched game, made from blocks instead of typed Lua.",
                picture: Some(Picture::Blocks),
            },
            Step {
                title: "Add a block",
                text: "Drag a block from the palette at the side and drop it under an event \
                       block, such as when touched. It snaps into place and runs in order \
                       from the top.",
                picture: None,
            },
            Step {
                title: "See the Lua",
                text: "Press View as Lua to see the code the blocks become. Blocks are \
                       another way to write Lua, so the game runs exactly the same either way.",
                picture: Some(Picture::Code {
                    file: "pad (as Lua)",
                    code: "workspace.Pad.Touched:Connect(function(otherPart)\n    task.wait(0.5)\nend)",
                }),
            },
            Step {
                title: "Switch any script",
                text: "The bar above a Script's tab switches it between Code, Blocks and \
                       Graph (Blueprint-style nodes and wires) at any time. Lua that has no \
                       block shows as a gray Lua block or node, so nothing is lost.",
                picture: None,
            },
            Step {
                title: "Play it",
                text: "Press Play (F5). The balls land on the pad and it lights up, just like \
                       the Lua version.",
                picture: Some(Picture::Touch),
            },
        ],
        look_up: &["Part.Touched", "task.wait"],
    },
    Tutorial {
        title: "Wait and repeat",
        icon: icons::ARROWS_CLOCKWISE,
        summary: "Make things happen over time with task.wait and loops.",
        sample: "tasks",
        sample_name: "Hello Tasks",
        steps: &[
            Step {
                title: "Open the sample",
                text: "Hello Tasks has a Lamp and a Spinner, and two scripts: `blink` and \
                       `spin`. Double-click `blink`.",
                picture: Some(Picture::Code {
                    file: "blink.server.lua",
                    code: "while true do\n    task.wait(1)\n    if lamp.Color == red then\n        lamp.Color = blue\n    else\n        lamp.Color = red\n    end\nend",
                }),
            },
            Step {
                title: "Waiting pauses one script",
                text: "`task.wait(1)` pauses only this script for a second. The game keeps \
                       drawing and the other scripts keep running, so a loop that waits is \
                       safe.",
                picture: None,
            },
            Step {
                title: "Play it",
                text: "Press Play (F5). The lamp switches between red and blue once a second \
                       while the spinner turns.",
                picture: Some(Picture::Console(&["blink 1", "blink 2", "blink 3"])),
            },
            Step {
                title: "A loop that never waits",
                text: "A `while true do` loop with no wait never lets the game go on. After \
                       three seconds the engine stops that script and says so in the \
                       Console; the editor and the other scripts carry on.",
                picture: None,
            },
        ],
        look_up: &["task.wait", "task.spawn", "task.delay"],
    },
    Tutorial {
        title: "Make a menu",
        icon: icons::LAYOUT,
        summary: "Put a menu on the screen and make its button do something.",
        sample: "ui",
        sample_name: "Hello UI",
        steps: &[
            Step {
                title: "Open the sample",
                text: "UI lives in a Screen. Hello UI has one, MainMenu, with a Menu \
                       frame holding a Title, a StartButton and a Status line.",
                picture: Some(Picture::Tree {
                    title: "Explorer",
                    rows: &[
                        (0, icons::GLOBE_HEMISPHERE_WEST, "World"),
                        (1, icons::DESKTOP, "MainMenu"),
                        (2, icons::SQUARE, "Menu"),
                        (3, icons::TEXT_T, "Title"),
                        (3, icons::CURSOR_CLICK, "StartButton"),
                        (3, icons::TEXT_T, "Status"),
                    ],
                    selected: 4,
                }),
            },
            Step {
                title: "Insert UI",
                text: "The Interface tab inserts a Screen, then Frames, Text and Buttons into it. \
                       Drag an element's handles in the viewport to place and size it.",
                picture: Some(Picture::Ribbon {
                    tab: BuiltInTab::Ui,
                    buttons: &[
                        (icons::DESKTOP, "Screen"),
                        (icons::SQUARE, "Panel"),
                        (icons::TEXT_T, "Text"),
                        (icons::CURSOR_CLICK, "Button"),
                        (icons::IMAGE, "Image"),
                    ],
                    pressed: 3,
                }),
            },
            Step {
                title: "Style it",
                text: "The sample's look comes from `ui.css`. Select an element and use the \
                       Style section in Properties to change its CSS.",
                picture: None,
            },
            Step {
                title: "Make the button work",
                text: "Clicks are read on the player's side, so the script is a ClientScript: \
                       `menu`, in PlayerScripts. It connects to the button's \
                       `Activated` event.",
                picture: Some(Picture::Code {
                    file: "menu.client.lua",
                    code: "local menu = workspace.MainMenu.Menu\nlocal status = menu.Status\n\nmenu.StartButton.Activated:Connect(function()\n    status.Text = \"Button activated!\"\nend)",
                }),
            },
            Step {
                title: "Play it",
                text: "Press Play (F5) and click the button. The status line changes.",
                picture: Some(Picture::Menu),
            },
        ],
        look_up: &["Screen", "Button.Activated", "Label.Text"],
    },
    Tutorial {
        title: "Light a scene",
        icon: icons::LIGHTBULB,
        summary: "Add point, spot and rect lights, in parts or on their own, and tune them.",
        sample: "lights",
        sample_name: "Hello Lights",
        steps: &[
            Step {
                title: "Open the sample",
                text: "A light shines from the part it's in. Hello Lights has a PointLight \
                       in the Lamp, which shines every way, and a SpotLight in the Spotlight \
                       part, which shines in a cone.",
                picture: Some(Picture::Tree {
                    title: "Explorer",
                    rows: &[
                        (0, icons::GLOBE_HEMISPHERE_WEST, "World"),
                        (1, icons::CUBE, "Floor"),
                        (1, icons::CUBE, "Lamp"),
                        (2, icons::LIGHTBULB, "PointLight"),
                        (1, icons::CUBE, "Spotlight"),
                        (2, icons::FLASHLIGHT, "SpotLight"),
                    ],
                    selected: 3,
                }),
            },
            Step {
                title: "Add a light",
                text: "Select a part, then press Point Light, Spot Light or Rect Light in the \
                       Lights & Sky group of the World tab. The light goes into the part. With \
                       nothing selected, it stands on its own where the camera looks, shown as \
                       an icon: drag the icon, or use Move and Rotate, to place it. Or pick a \
                       light from the Lighting dropdown on the Build tab and click where it \
                       should go.",
                picture: Some(Picture::Ribbon {
                    tab: BuiltInTab::World,
                    buttons: &[
                        (icons::LIGHTBULB, "Point Light"),
                        (icons::FLASHLIGHT, "Spot Light"),
                        (icons::FRAME_CORNERS, "Rect Light"),
                        (icons::SUN, "Atmosphere"),
                        (icons::SPARKLE, "Particles"),
                    ],
                    pressed: 0,
                }),
            },
            Step {
                title: "Tune it",
                text: "Select the light and drag its handles in the Scene view: how far it \
                       reaches, a spot light's cone and a rect light's size. The bar under the \
                       view sets its brightness, temperature, color and shadows; every setting \
                       is in Properties too.",
                picture: None,
            },
            Step {
                title: "Shadows and sky",
                text: "Select Lighting in the Explorer for shadows and their softness, the \
                       sky and bloom. Turn off `CastShadow` on a part to stop it casting a \
                       shadow.",
                picture: None,
            },
            Step {
                title: "Play it",
                text: "Press Play (F5). The script `lights` adds 120 more colored lights and \
                       animates them.",
                picture: None,
            },
        ],
        look_up: &[
            "PointLight",
            "SpotLight",
            "RectLight",
            "PointLight.Brightness",
        ],
    },
    Tutorial {
        title: "Play a sound",
        icon: icons::SPEAKER_HIGH,
        summary: "Add sounds, preview them, and play them from a script.",
        sample: "audio",
        sample_name: "Hello Audio",
        steps: &[
            Step {
                title: "Open the sample",
                text: "Hello Audio has two Sounds in the World: Music, which plays when \
                       the game starts, and Chime, which plays when the ball lands on the \
                       Pad.",
                picture: Some(Picture::Tree {
                    title: "Explorer",
                    rows: &[
                        (0, icons::GLOBE_HEMISPHERE_WEST, "World"),
                        (1, icons::CUBE, "Floor"),
                        (1, icons::CUBE, "Pad"),
                        (1, icons::SPHERE, "Ball"),
                        (1, icons::SPEAKER_HIGH, "Chime"),
                        (1, icons::SPEAKER_HIGH, "Music"),
                    ],
                    selected: 4,
                }),
            },
            Step {
                title: "Preview a sound",
                text: "Select Chime. Properties shows its file, `Volume` and `Looped`; press \
                       ▶ next to the file to hear it without playing the game.",
                picture: None,
            },
            Step {
                title: "Add your own",
                text: "Select a part and press Sound on the World tab, then pick an audio \
                       file in Properties. Turn on `Playing` to start it with the game.",
                picture: None,
            },
            Step {
                title: "Play it from a script",
                text: "The script `sound` starts the music and plays the chime each time \
                       something touches the pad.",
                picture: Some(Picture::Code {
                    file: "sound.server.lua",
                    code: "local pad = workspace.Pad\nlocal chime = workspace.Chime\n\nworkspace.Music:Play()\npad.Touched:Connect(function()\n    chime:Play()\nend)",
                }),
            },
        ],
        look_up: &["Sound", "Sound.Play", "Sound.Volume"],
    },
    Tutorial {
        title: "Send a message to the server",
        icon: icons::BROADCAST,
        summary: "Read keys on the player's side and move a block on the server.",
        sample: "remote",
        sample_name: "Hello Remote",
        steps: &[
            Step {
                title: "Two sides",
                text: "Scripts run on the server, which decides what really happens. \
                       ClientScripts run on each player's side, where the keyboard and the \
                       screen are. A NetworkEvent carries a message between them.",
                picture: Some(Picture::Flow(&[
                    (icons::KEYBOARD, "ClientScript reads the keys"),
                    (icons::BROADCAST, "MoveRequest:FireServer"),
                    (icons::HARD_DRIVES, "Script moves the block"),
                ])),
            },
            Step {
                title: "Open the sample",
                text: "MoveRequest is a NetworkEvent in SharedStorage, which both sides \
                       can see. `keys` is a ClientScript in PlayerScripts and `mover` \
                       is a Script.",
                picture: Some(Picture::Tree {
                    title: "Explorer",
                    rows: &[
                        (0, icons::PACKAGE, "SharedStorage"),
                        (1, icons::BROADCAST, "MoveRequest"),
                        (0, icons::HARD_DRIVES, "ServerScripts"),
                        (1, icons::FILE_CODE, "mover"),
                        (0, icons::USERS, "PlayerSetup"),
                        (1, icons::FOLDER, "PlayerScripts"),
                        (2, icons::USER, "keys"),
                    ],
                    selected: 1,
                }),
            },
            Step {
                title: "Check what arrives",
                text: "The server's handler gets the player who sent the message first. \
                       Anything a player sends could be wrong, so `mover` checks it before \
                       moving the block.",
                picture: Some(Picture::Code {
                    file: "mover.server.lua",
                    code: "MoveRequest.OnServerEvent:Connect(function(_player, direction, seconds)\n    if type(seconds) ~= \"number\" then\n        return\n    end\n    -- move the block\nend)",
                }),
            },
            Step {
                title: "Play it",
                text: "Press Play (F5), click the viewport and hold the arrow keys. The blue \
                       block moves. To make a NetworkEvent of your own, right-click \
                       SharedStorage and choose Insert > NetworkEvent.",
                picture: None,
            },
        ],
        look_up: &[
            "NetworkEvent.FireServer",
            "NetworkEvent.OnServerEvent",
            "InputService",
        ],
    },
];
