//! The UI kit's ready-made components (`axcenity_ui::kit`), put together:
//! a card with its title, text and buttons, a modal, tabs, a loading
//! bar. The Components section of the UI Designer's left panel inserts
//! them, in the tone and size picked there, as one undo step. Each is
//! built in a world of its own and handed over as a [`UiClipboard`], so
//! inserting it is pasting it. Their looks are the kit's classes, so they
//! need a theme above them: [`theme_above`] says whether one is.

use axcenity_core::{ClassName, InstanceId, UDim2, Value, World};
use axcenity_locale::tr_key;

use crate::arrange::UiClipboard;

/// The tone and size picked for the next component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// One of `axcenity_ui::kit::TONES`.
    pub tone: &'static str,
    /// `""` (medium), `"sm"` or `"lg"`.
    pub size: &'static str,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            tone: "primary",
            size: "",
        }
    }
}

/// The sizes offered, as (class, name).
pub const SIZES: &[(&str, &str)] = &[
    ("sm", tr_key("Small")),
    ("", tr_key("Medium")),
    ("lg", tr_key("Large")),
];

/// A component in the catalog.
#[derive(Clone, Copy, Debug)]
pub struct Component {
    pub name: &'static str,
    /// The heading it's listed under: one of [`GROUPS`].
    pub group: &'static str,
    /// What it's for, on hover.
    pub about: &'static str,
    build: fn(&mut Builder, Look) -> InstanceId,
}

impl PartialEq for Component {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

/// The catalog's headings, in order.
pub const GROUPS: &[&str] = &[
    tr_key("Actions"),
    tr_key("Feedback"),
    tr_key("Loading"),
    tr_key("Forms"),
    tr_key("Layout"),
    tr_key("Data"),
];

/// Every component, by group.
pub const COMPONENTS: &[Component] = &[
    Component {
        name: tr_key("Button"),
        group: tr_key("Actions"),
        about: tr_key("A solid button in the tone"),
        build: |b, look| {
            b.root(
                ClassName::TextButton,
                "Button",
                &look.classes("btn", true),
                [120.0, 40.0],
                "Button",
            )
        },
    },
    Component {
        name: tr_key("Soft button"),
        group: tr_key("Actions"),
        about: tr_key("A quieter button: a tinted fill"),
        build: |b, look| {
            b.root(
                ClassName::TextButton,
                "Button",
                &look.classes("btn soft", true),
                [120.0, 40.0],
                "Button",
            )
        },
    },
    Component {
        name: tr_key("Outline button"),
        group: tr_key("Actions"),
        about: tr_key("A button drawn as an outline"),
        build: |b, look| {
            b.root(
                ClassName::TextButton,
                "Button",
                &look.classes("btn outline", true),
                [120.0, 40.0],
                "Button",
            )
        },
    },
    Component {
        name: tr_key("Ghost button"),
        group: tr_key("Actions"),
        about: tr_key("Text that lights up on hover, for less important actions"),
        build: |b, look| {
            b.root(
                ClassName::TextButton,
                "Button",
                &look.classes("btn ghost", false),
                [120.0, 40.0],
                "Button",
            )
        },
    },
    Component {
        name: tr_key("Round button"),
        group: tr_key("Actions"),
        about: tr_key("A circle with one symbol, such as + or ×"),
        build: |b, look| {
            b.root(
                ClassName::TextButton,
                "RoundButton",
                &look.classes("btn circle", true),
                [40.0, 40.0],
                "+",
            )
        },
    },
    Component {
        name: tr_key("Badge"),
        group: tr_key("Feedback"),
        about: tr_key("A small label: New, 3, Online"),
        build: |b, look| {
            b.root(
                ClassName::TextLabel,
                "Badge",
                &look.classes("badge", true),
                [64.0, 22.0],
                "New",
            )
        },
    },
    Component {
        name: tr_key("Alert"),
        group: tr_key("Feedback"),
        about: tr_key("A message bar with an icon, in the tone (info by default)"),
        build: |b, look| {
            let tone = if look.tone == "primary" {
                "info"
            } else {
                look.tone
            };
            let alert = b.root(
                ClassName::Frame,
                "Alert",
                &format!("alert {tone}"),
                [360.0, 48.0],
                "",
            );
            b.add(
                alert,
                ClassName::TextLabel,
                "Icon",
                "alert-icon",
                [16.0, 24.0],
                "!",
            );
            b.add(
                alert,
                ClassName::TextLabel,
                "Message",
                "alert-text",
                [280.0, 24.0],
                "Progress saved",
            );
            alert
        },
    },
    Component {
        name: tr_key("Toasts"),
        group: tr_key("Feedback"),
        about: tr_key("A column of short messages, for the corner of the screen"),
        build: |b, look| {
            let toast = b.root(ClassName::Frame, "Toasts", "toast", [300.0, 104.0], "");
            for (name, tone, text) in [
                ("Saved", "success", "Game saved"),
                ("Joined", look.tone, "Sam joined the server"),
            ] {
                let tone = if tone == "primary" { "info" } else { tone };
                let alert = b.add(
                    toast,
                    ClassName::Frame,
                    name,
                    &format!("alert {tone}"),
                    [300.0, 48.0],
                    "",
                );
                b.add(
                    alert,
                    ClassName::TextLabel,
                    "Icon",
                    "alert-icon",
                    [16.0, 24.0],
                    "!",
                );
                b.add(
                    alert,
                    ClassName::TextLabel,
                    "Message",
                    "alert-text",
                    [230.0, 24.0],
                    text,
                );
            }
            toast
        },
    },
    Component {
        name: tr_key("Key hint"),
        group: tr_key("Feedback"),
        about: tr_key("A key to press and what it does"),
        build: |b, _| {
            let hint = b.root(ClassName::Frame, "KeyHint", "", [180.0, 30.0], "");
            b.transparent(hint);
            let key = b.add(hint, ClassName::TextLabel, "Key", "kbd", [32.0, 30.0], "E");
            b.place(key, [0.0, 0.0]);
            let what = b.add(
                hint,
                ClassName::TextLabel,
                "Action",
                "muted",
                [140.0, 30.0],
                "to interact",
            );
            b.place(what, [40.0, 0.0]);
            hint
        },
    },
    Component {
        name: tr_key("Progress bar"),
        group: tr_key("Loading"),
        about: tr_key("How far something has got: set its Value, or Track a task from a script"),
        build: |b, look| {
            let bar = b.root(
                ClassName::ProgressBar,
                "ProgressBar",
                &format!("progress {}", look.tone),
                [240.0, look.bar_height()],
                "",
            );
            b.set(bar, "Value", Value::Number(60.0));
            bar
        },
    },
    Component {
        name: tr_key("Ring"),
        group: tr_key("Loading"),
        about: tr_key("A progress bar drawn as a circle"),
        build: |b, look| {
            let side = look.ring_side();
            let ring = b.root(
                ClassName::ProgressBar,
                "ProgressRing",
                &format!("progress {}", look.tone),
                [side, side],
                "",
            );
            b.set(ring, "Shape", Value::String("Ring".into()));
            b.set(ring, "Value", Value::Number(60.0));
            ring
        },
    },
    Component {
        name: tr_key("Spinner"),
        group: tr_key("Loading"),
        about: tr_key("A spinning ring, for waits with no known end"),
        build: |b, look| {
            let side = look.ring_side() * 0.75;
            let ring = b.root(
                ClassName::ProgressBar,
                "Spinner",
                &format!("progress bare {}", look.tone),
                [side, side],
                "",
            );
            b.set(ring, "Shape", Value::String("Ring".into()));
            b.set(ring, "Indeterminate", Value::Bool(true));
            ring
        },
    },
    Component {
        name: tr_key("Loading bar"),
        group: tr_key("Loading"),
        about: tr_key("What's loading over a bar that slides until the work says how far it is"),
        build: |b, look| {
            let panel = b.root(ClassName::Frame, "Loading", "", [320.0, 44.0], "");
            b.transparent(panel);
            let label = b.add(
                panel,
                ClassName::TextLabel,
                "Status",
                "caption",
                [320.0, 24.0],
                "Loading…",
            );
            b.place(label, [0.0, 0.0]);
            let bar = b.add(
                panel,
                ClassName::ProgressBar,
                "Bar",
                &format!("progress {}", look.tone),
                [320.0, 8.0],
                "",
            );
            b.place(bar, [0.0, 32.0]);
            b.set(bar, "Indeterminate", Value::Bool(true));
            panel
        },
    },
    Component {
        name: tr_key("Skeleton"),
        group: tr_key("Loading"),
        about: tr_key("A grey placeholder where something is still loading"),
        build: |b, _| b.root(ClassName::Frame, "Skeleton", "skeleton", [240.0, 16.0], ""),
    },
    Component {
        name: tr_key("Text field"),
        group: tr_key("Forms"),
        about: tr_key("A box to type in"),
        build: |b, look| {
            let field = b.root(
                ClassName::TextBox,
                "Field",
                &look.classes("field", false),
                [280.0, look.field_height()],
                "",
            );
            b.set(field, "Placeholder", Value::String("Player name".into()));
            field
        },
    },
    Component {
        name: tr_key("Dropdown"),
        group: tr_key("Forms"),
        about: tr_key("A choice from a list"),
        build: |b, look| {
            let select = b.root(
                ClassName::Dropdown,
                "Dropdown",
                &look.classes("select", false),
                [220.0, look.field_height()],
                "",
            );
            b.set(select, "Options", Value::String("Low\nMedium\nHigh".into()));
            b.set(select, "Placeholder", Value::String("Quality".into()));
            select
        },
    },
    Component {
        name: tr_key("Switch"),
        group: tr_key("Forms"),
        about: tr_key("On or off"),
        build: |b, look| {
            let switch = b.root(
                ClassName::Toggle,
                "Switch",
                &format!("switch {}", look.tone),
                [52.0, 28.0],
                "",
            );
            b.set(switch, "Value", Value::Bool(true));
            switch
        },
    },
    Component {
        name: tr_key("Checkbox"),
        group: tr_key("Forms"),
        about: tr_key("A box to tick"),
        build: |b, look| {
            let check = b.root(
                ClassName::Toggle,
                "Checkbox",
                &format!("checkbox {}", look.tone),
                [28.0, 28.0],
                "",
            );
            b.set(check, "Style", Value::String("Checkbox".into()));
            b.set(check, "Value", Value::Bool(true));
            check
        },
    },
    Component {
        name: tr_key("Slider"),
        group: tr_key("Forms"),
        about: tr_key("A value picked along a track"),
        build: |b, look| {
            let range = b.root(
                ClassName::Slider,
                "Slider",
                &look.classes("range", true),
                [240.0, 24.0],
                "",
            );
            b.set(range, "Value", Value::Number(50.0));
            range
        },
    },
    Component {
        name: tr_key("Setting row"),
        group: tr_key("Forms"),
        about: tr_key("A setting's name with a switch beside it"),
        build: |b, look| {
            let row = b.root(ClassName::Frame, "Setting", "list-row", [320.0, 48.0], "");
            b.add(
                row,
                ClassName::TextLabel,
                "Label",
                "text",
                [220.0, 24.0],
                "Show subtitles",
            );
            let switch = b.add(
                row,
                ClassName::Toggle,
                "Switch",
                &format!("switch {}", look.tone),
                [52.0, 28.0],
                "",
            );
            b.set(switch, "Value", Value::Bool(true));
            row
        },
    },
    Component {
        name: tr_key("Card"),
        group: tr_key("Layout"),
        about: tr_key("A panel with a title, text and buttons"),
        build: |b, look| {
            let card = b.root(ClassName::Frame, "Card", "card", [340.0, 190.0], "");
            b.add(
                card,
                ClassName::TextLabel,
                "Title",
                "card-title",
                [300.0, 28.0],
                "Forest Outpost",
            );
            b.add(
                card,
                ClassName::TextLabel,
                "Body",
                "card-text",
                [300.0, 44.0],
                "A quiet camp at the edge of the woods.",
            );
            let actions = b.add(
                card,
                ClassName::Frame,
                "Actions",
                "card-actions",
                [300.0, 40.0],
                "",
            );
            b.add(
                actions,
                ClassName::TextButton,
                "Secondary",
                "btn ghost",
                [90.0, 36.0],
                "Details",
            );
            b.add(
                actions,
                ClassName::TextButton,
                "Primary",
                &format!("btn {}", look.tone),
                [100.0, 36.0],
                "Travel",
            );
            card
        },
    },
    Component {
        name: tr_key("Modal"),
        group: tr_key("Layout"),
        about: tr_key("A dimmed screen with a box asking a question. It fills what it's put in"),
        build: |b, look| {
            let tone = if look.tone == "primary" {
                "danger"
            } else {
                look.tone
            };
            // Its CSS fills the parent and centres the box.
            let modal = b.root(ClassName::Frame, "Modal", "modal", [400.0, 240.0], "");
            let size = UDim2::new(1.0, 0.0, 1.0, 0.0);
            b.set(modal, "Size", Value::UDim2(size));
            let modal_box = b.add(
                modal,
                ClassName::Frame,
                "Box",
                "modal-box",
                [400.0, 200.0],
                "",
            );
            b.add(
                modal_box,
                ClassName::TextLabel,
                "Title",
                "modal-title",
                [340.0, 30.0],
                "Leave the game?",
            );
            b.add(
                modal_box,
                ClassName::TextLabel,
                "Body",
                "modal-text",
                [340.0, 24.0],
                "Unsaved progress will be lost.",
            );
            let actions = b.add(
                modal_box,
                ClassName::Frame,
                "Actions",
                "modal-actions",
                [340.0, 40.0],
                "",
            );
            b.add(
                actions,
                ClassName::TextButton,
                "Cancel",
                "btn ghost",
                [90.0, 36.0],
                "Stay",
            );
            b.add(
                actions,
                ClassName::TextButton,
                "Confirm",
                &format!("btn {tone}"),
                [90.0, 36.0],
                "Leave",
            );
            modal
        },
    },
    Component {
        name: tr_key("Navbar"),
        group: tr_key("Layout"),
        about: tr_key("A bar across the top with the game's name and links"),
        build: |b, _| {
            let nav = b.root(ClassName::Frame, "Navbar", "navbar", [640.0, 56.0], "");
            b.add(
                nav,
                ClassName::TextLabel,
                "Title",
                "heading",
                [200.0, 36.0],
                "My Game",
            );
            for name in ["Play", "Settings", "Quit"] {
                b.add(
                    nav,
                    ClassName::TextButton,
                    name,
                    "btn ghost sm",
                    [80.0, 32.0],
                    name,
                );
            }
            nav
        },
    },
    Component {
        name: tr_key("Tabs"),
        group: tr_key("Layout"),
        about: tr_key("Pages to switch between; the shown one has the class active"),
        build: |b, look| {
            let tabs = b.root(
                ClassName::Frame,
                "Tabs",
                &format!("tabs {}", look.tone),
                [360.0, 44.0],
                "",
            );
            for (i, name) in ["Graphics", "Sound", "Controls"].into_iter().enumerate() {
                let class = if i == 0 { "tab active" } else { "tab" };
                b.add(
                    tabs,
                    ClassName::TextButton,
                    name,
                    class,
                    [110.0, 36.0],
                    name,
                );
            }
            tabs
        },
    },
    Component {
        name: tr_key("Menu"),
        group: tr_key("Layout"),
        about: tr_key("A list of choices, such as a pause menu"),
        build: |b, look| {
            let menu = b.root(
                ClassName::Frame,
                "Menu",
                &format!("menu {}", look.tone),
                [220.0, 168.0],
                "",
            );
            b.add(
                menu,
                ClassName::TextLabel,
                "Heading",
                "menu-title",
                [200.0, 24.0],
                "Game",
            );
            for (i, name) in ["Resume", "Settings", "Leave"].into_iter().enumerate() {
                let class = if i == 0 {
                    "menu-item active"
                } else {
                    "menu-item"
                };
                b.add(
                    menu,
                    ClassName::TextButton,
                    name,
                    class,
                    [208.0, 36.0],
                    name,
                );
            }
            menu
        },
    },
    Component {
        name: tr_key("Collapse"),
        group: tr_key("Layout"),
        about: tr_key("A heading with more under it"),
        build: |b, _| {
            let collapse = b.root(ClassName::Frame, "Collapse", "collapse", [320.0, 96.0], "");
            b.add(
                collapse,
                ClassName::TextButton,
                "Heading",
                "collapse-title",
                [320.0, 40.0],
                "How do I play?",
            );
            b.add(
                collapse,
                ClassName::TextLabel,
                "Body",
                "collapse-content",
                [320.0, 48.0],
                "Reach the flag before time runs out.",
            );
            collapse
        },
    },
    Component {
        name: tr_key("Divider"),
        group: tr_key("Layout"),
        about: tr_key("A thin line between parts"),
        build: |b, _| b.root(ClassName::Frame, "Divider", "divider", [320.0, 1.0], ""),
    },
    Component {
        name: tr_key("Stat"),
        group: tr_key("Data"),
        about: tr_key("A number with a title and a note, such as coins or score"),
        build: |b, _| {
            let stat = b.root(ClassName::Frame, "Stat", "stat", [220.0, 116.0], "");
            b.add(
                stat,
                ClassName::TextLabel,
                "Title",
                "stat-title",
                [190.0, 22.0],
                "Coins",
            );
            b.add(
                stat,
                ClassName::TextLabel,
                "Value",
                "stat-value",
                [190.0, 40.0],
                "12,480",
            );
            b.add(
                stat,
                ClassName::TextLabel,
                "Note",
                "stat-desc",
                [190.0, 18.0],
                "+320 today",
            );
            stat
        },
    },
    Component {
        name: tr_key("Steps"),
        group: tr_key("Data"),
        about: tr_key("Where the player is in a sequence of steps"),
        build: |b, look| {
            let steps = b.root(
                ClassName::Frame,
                "Steps",
                &format!("steps {}", look.tone),
                [440.0, 32.0],
                "",
            );
            for (i, (name, state)) in [("Account", "done"), ("Avatar", "current"), ("Play", "")]
                .into_iter()
                .enumerate()
            {
                if i > 0 {
                    let line = if state.is_empty() {
                        "step-line"
                    } else {
                        "step-line done"
                    };
                    b.add(
                        steps,
                        ClassName::Frame,
                        &format!("Line{i}"),
                        line,
                        [40.0, 4.0],
                        "",
                    );
                }
                b.add(
                    steps,
                    ClassName::TextLabel,
                    name,
                    &format!("step {state}"),
                    [100.0, 30.0],
                    name,
                );
            }
            steps
        },
    },
    Component {
        name: tr_key("List"),
        group: tr_key("Data"),
        about: tr_key("Rows of items, such as players or saves"),
        build: |b, look| {
            let list = b.root(
                ClassName::Frame,
                "List",
                &format!("list {}", look.tone),
                [320.0, 150.0],
                "",
            );
            for (i, name) in ["Slot 1", "Slot 2", "Slot 3"].into_iter().enumerate() {
                let class = if i == 0 {
                    "list-row active"
                } else {
                    "list-row"
                };
                let row = b.add(
                    list,
                    ClassName::Frame,
                    &format!("Row{}", i + 1),
                    class,
                    [320.0, 48.0],
                    "",
                );
                b.add(
                    row,
                    ClassName::TextLabel,
                    "Label",
                    "text",
                    [180.0, 24.0],
                    name,
                );
                b.add(
                    row,
                    ClassName::TextLabel,
                    "Note",
                    "caption",
                    [80.0, 24.0],
                    "2 h",
                );
            }
            list
        },
    },
    Component {
        name: tr_key("Avatar"),
        group: tr_key("Data"),
        about: tr_key("A player's initials in a circle"),
        build: |b, look| {
            b.root(
                ClassName::TextLabel,
                "Avatar",
                &format!("avatar-text ring {}", look.tone),
                [48.0, 48.0],
                "AJ",
            )
        },
    },
    Component {
        name: tr_key("Chat bubbles"),
        group: tr_key("Data"),
        about: tr_key("Messages from others and from the player (mine)"),
        build: |b, _| {
            let chat = b.root(ClassName::Frame, "Chat", "", [260.0, 72.0], "");
            b.transparent(chat);
            let theirs = b.add(
                chat,
                ClassName::TextLabel,
                "Theirs",
                "chat-bubble",
                [150.0, 28.0],
                "gg!",
            );
            b.place(theirs, [0.0, 0.0]);
            let mine = b.add(
                chat,
                ClassName::TextLabel,
                "Mine",
                "chat-bubble mine",
                [150.0, 28.0],
                "Ready?",
            );
            b.place(mine, [110.0, 36.0]);
            chat
        },
    },
];

impl Look {
    /// `base` with the size and, when `toned`, the tone: `btn primary lg`.
    fn classes(self, base: &str, toned: bool) -> String {
        let mut classes = base.to_owned();
        for extra in [if toned { self.tone } else { "" }, self.size] {
            if !extra.is_empty() {
                classes.push(' ');
                classes.push_str(extra);
            }
        }
        classes
    }

    fn bar_height(self) -> f32 {
        match self.size {
            "sm" => 6.0,
            "lg" => 16.0,
            _ => 10.0,
        }
    }

    fn ring_side(self) -> f32 {
        match self.size {
            "sm" => 40.0,
            "lg" => 88.0,
            _ => 64.0,
        }
    }

    fn field_height(self) -> f32 {
        match self.size {
            "sm" => 32.0,
            "lg" => 48.0,
            _ => 40.0,
        }
    }
}

/// Builds a component in a world of its own.
struct Builder {
    world: World,
    gui: InstanceId,
}

impl Builder {
    fn new() -> Self {
        let mut world = World::new();
        let gui = world.create(ClassName::ScreenGui).expect("a Screen");
        let workspace = world.workspace();
        world
            .set_parent(gui, Some(workspace))
            .expect("in the World");
        Self { world, gui }
    }

    /// The component itself, in the ScreenGui.
    fn root(
        &mut self,
        class: ClassName,
        name: &str,
        classes: &str,
        size: [f32; 2],
        text: &str,
    ) -> InstanceId {
        let gui = self.gui;
        self.add(gui, class, name, classes, size, text)
    }

    /// A `class` named `name` in `parent`, `size` design pixels, with
    /// `classes` and (when it has Text) `text`.
    fn add(
        &mut self,
        parent: InstanceId,
        class: ClassName,
        name: &str,
        classes: &str,
        [w, h]: [f32; 2],
        text: &str,
    ) -> InstanceId {
        let id = self.world.create(class).expect("a UI element");
        self.world
            .set_parent(id, Some(parent))
            .expect("a UI parent");
        let _ = self.world.set_name(id, name.to_owned());
        self.set(id, "Class", Value::String(classes.trim().to_owned()));
        self.set(id, "Size", Value::UDim2(UDim2::new(0.0, w, 0.0, h)));
        if !text.is_empty() {
            self.set(id, "Text", Value::String(text.to_owned()));
        }
        id
    }

    /// Sets `property` when `id` has it.
    fn set(&mut self, id: InstanceId, property: &str, value: Value) {
        if self
            .world
            .get(id)
            .is_some_and(|instance| instance.property(property).is_some())
        {
            let _ = self.world.set_property(id, property, value);
        }
    }

    fn place(&mut self, id: InstanceId, [x, y]: [f32; 2]) {
        self.set(id, "Position", Value::UDim2(UDim2::new(0.0, x, 0.0, y)));
    }

    /// A Frame that only holds others: nothing drawn behind them.
    fn transparent(&mut self, id: InstanceId) {
        self.set(id, "BackgroundTransparency", Value::Number(1.0));
    }
}

impl Component {
    /// The component in `look`, its top left `at` design pixels from its
    /// parent's, ready to paste (its looks are classes, so no rules come
    /// with it).
    pub fn clipboard(&self, look: Look, at: [f32; 2]) -> UiClipboard {
        let mut builder = Builder::new();
        let root = (self.build)(&mut builder, look);
        // A modal fills what it's put in, wherever it's dropped.
        if self.name != "Modal" {
            builder.place(root, at);
        }
        UiClipboard {
            prefab: axcenity_project::write_prefab(&builder.world, &[root]),
            rules: Vec::new(),
        }
    }

    /// Finds a component by name.
    pub fn named(name: &str) -> Option<&'static Component> {
        COMPONENTS.iter().find(|component| component.name == name)
    }
}

/// The theme `id` or something around it has (its own `Theme`, else the
/// nearest Frame's, ScrollingFrame's, ScreenGui's or BillboardGui's), or
/// `None` when nothing is themed and the kit's classes would draw plain.
pub fn theme_above(world: &World, id: InstanceId) -> Option<String> {
    let mut at = Some(id);
    while let Some(here) = at {
        let instance = world.get(here)?;
        if let Some(theme) = instance.property("Theme").and_then(Value::as_str)
            && !theme.trim().is_empty()
        {
            return Some(theme.trim().to_owned());
        }
        at = instance.parent();
    }
    None
}

#[cfg(test)]
#[path = "components_tests.rs"]
mod tests;
