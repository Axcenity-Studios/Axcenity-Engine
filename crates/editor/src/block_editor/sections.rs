//! What pieces each block is drawn from: `sections` lists a block's rows
//! of labels, typed fields, menus, object slots and the mouths that hold
//! other blocks, and `reporter_parts` does the same for a reporter.

use super::*;

/// Which objects an object menu offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Filter {
    Parts,
    Sounds,
    Buttons,
    Texts,
    PageLayouts,
    ScrollingFrames,
    /// Sliders, Toggles, Dropdowns and ProgressBars: what has a `Value`.
    Widgets,
    Gui,
    Animators,
    Animations,
    IkControls,
    Ragdolls,
    Sequences,
    /// NavigationAgents.
    Agents,
    Splines,
    SplineFollowers,
    Checkpoints,
    Seats,
    Prompts,
    ClickDetectors,
    /// ThirdPersonControllers and FirstPersonControllers.
    Controllers,
    Any,
    /// Anything, or the Workspace itself (an empty path): where children are.
    Places,
}

impl Filter {
    pub(super) fn matches(self, class: ClassName) -> bool {
        match self {
            Filter::Parts => class.is_base_part(),
            Filter::Sounds => class == ClassName::Sound,
            Filter::Buttons => class == ClassName::TextButton,
            Filter::Texts => {
                matches!(
                    class,
                    ClassName::TextLabel | ClassName::TextButton | ClassName::TextBox
                )
            }
            Filter::PageLayouts => class == ClassName::PageLayout,
            Filter::ScrollingFrames => class == ClassName::ScrollingFrame,
            Filter::Widgets => class.is_value_widget(),
            Filter::Animators => class == ClassName::Animator,
            Filter::Animations => class == ClassName::Animation,
            Filter::IkControls => class == ClassName::IKControl,
            Filter::Ragdolls => class == ClassName::Ragdoll,
            Filter::Sequences => class == ClassName::Sequence,
            Filter::Agents => class == ClassName::NavigationAgent,
            Filter::Splines => class == ClassName::Spline,
            Filter::SplineFollowers => class == ClassName::SplineFollower,
            Filter::Checkpoints => class == ClassName::Checkpoint,
            Filter::Seats => class.is_seat(),
            Filter::Prompts => class == ClassName::ProximityPrompt,
            Filter::ClickDetectors => class == ClassName::ClickDetector,
            Filter::Controllers => class.is_character_controller(),
            Filter::Gui => matches!(
                class,
                ClassName::ScreenGui
                    | ClassName::Frame
                    | ClassName::TextLabel
                    | ClassName::TextButton
                    | ClassName::ImageLabel
                    | ClassName::TextBox
                    | ClassName::PageLayout
                    | ClassName::Table
                    | ClassName::ScrollingFrame
                    | ClassName::Slider
                    | ClassName::Toggle
                    | ClassName::Dropdown
                    | ClassName::ProgressBar
            ),
            // Services (the ReplicatedStorage entry) aren't in the Workspace.
            Filter::Any | Filter::Places => !class.is_service(),
        }
    }

    /// A name to use when the Workspace has no object of this kind yet.
    pub(super) fn placeholder(self) -> &'static str {
        match self {
            Filter::Parts | Filter::Any => "Part",
            Filter::Places => "",
            Filter::Sounds => "Sound",
            Filter::Buttons => "Button",
            Filter::Texts => "Label",
            Filter::PageLayouts => "PageLayout",
            Filter::ScrollingFrames => "ScrollPanel",
            Filter::Widgets => "Slider",
            Filter::Gui => "Panel",
            Filter::Animators => "Model.Animator",
            Filter::Animations => "Model.Animation",
            Filter::IkControls => "Model.IKControl",
            Filter::Ragdolls => "Model.Ragdoll",
            Filter::Sequences => "Sequence",
            Filter::Agents => "Model.NavigationAgent",
            Filter::Splines => "Spline",
            Filter::SplineFollowers => "Part.SplineFollower",
            Filter::Checkpoints => "Checkpoint",
            Filter::Seats => "Seat",
            Filter::Prompts => "Part.ProximityPrompt",
            Filter::ClickDetectors => "Part.ClickDetector",
            Filter::Controllers => "Character.ThirdPersonController",
        }
    }
}

/// What a value slot expects, which decides its look, the value it's
/// reset to, and which reporters fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SlotKind {
    Number,
    Text,
    /// Any value: right-click to pick which kind.
    Any,
    /// A pointed slot (if, until): only true-or-false reporters fit.
    Condition,
    /// True or false, picked from a menu.
    Truth,
    Vector,
    Color,
    /// A scene object picked from a dropdown, or wired/dropped dynamically.
    Object(Filter),
}

impl SlotKind {
    pub(super) fn accepts(self, shape: BlockShape) -> bool {
        let slot = if self == SlotKind::Condition {
            BlockShape::Boolean
        } else {
            BlockShape::Value
        };
        slot.accepts(shape)
    }

    /// What's left in the slot when its reporter is dragged out.
    pub(super) fn empty(self) -> Expression {
        match self {
            SlotKind::Number => Expression::Number { value: 0.0 },
            SlotKind::Text | SlotKind::Any => Expression::Text {
                value: String::new(),
            },
            SlotKind::Condition => Expression::Boolean { value: false },
            SlotKind::Truth => Expression::Boolean { value: true },
            SlotKind::Vector => Expression::Vector3 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            SlotKind::Color => Expression::Color3 {
                r: 1.0,
                g: 1.0,
                b: 1.0,
            },
            SlotKind::Object(_) => Expression::ObjectPath {
                path: String::new(),
            },
        }
    }
}

/// One thing in a block's row.
pub(super) enum Part<'a> {
    Label(String),
    Icon(&'static str),
    Slot(&'a mut Expression, SlotKind),
    Property(&'a mut String, Option<ClassName>),
    Variable(&'a mut String),
    Key(&'a mut String),
    /// A name in an Animator's controller (a parameter, state or event),
    /// with the Animator's path, for the menu's suggestions.
    Name(&'a mut String, NameKind, String),
    Math(&'a mut MathOp),
    Compare(&'a mut Comparison),
    Logic(&'a mut LogicOp),
    Function(&'a mut MathFunction),
    /// One of a fixed list of names, such as an easing style.
    Choice(&'a mut String, &'static [&'static str]),
    /// Lua kept word for word, in a grey block. Switch to Code to change it.
    Code(String),
    /// A name or some Lua typed in: a method, parameters, a type.
    Text(&'a mut String),
    /// A comment block's `--` lines, typed in as a note without their `--`
    /// (see [`comment_body`]).
    Note(&'a mut String),
    /// A function in a value slot: its parameters. Its blocks are a mouth,
    /// so it's not a slot anything can be dropped into, but it counts as one.
    Params(&'a mut String),
}

/// A row of a block, or the mouth of a C-shaped block (if, repeat, ...)
/// with the blocks inside it.
pub(super) enum Section<'a> {
    Row(Vec<Part<'a>>),
    Mouth(&'a mut Vec<Block>),
}

/// The most lines of Lua a grey block shows.
pub(super) const CODE_LINES: usize = 14;

/// What a comment block's note says: each line without its `--` and the
/// space after it. `None` for a long comment (`--[[ … ]]`), which is shown
/// as its Lua.
pub(super) fn comment_body(text: &str) -> Option<String> {
    let mut lines = Vec::new();
    for line in text.lines() {
        let line = line.trim_start();
        let rest = line.strip_prefix("--").unwrap_or(line);
        // `[[` or `[==[` straight after the `--` opens a long comment.
        if rest
            .strip_prefix('[')
            .is_some_and(|open| open.trim_start_matches('=').starts_with('['))
        {
            return None;
        }
        lines.push(rest.strip_prefix(' ').unwrap_or(rest));
    }
    Some(lines.join("\n"))
}

/// The `--` comment lines that say `body`: [`comment_body`] the other way.
pub(super) fn comment_text(body: &str) -> String {
    body.split('\n')
        .map(|line| {
            if line.is_empty() {
                "--".to_owned()
            } else {
                format!("-- {line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The Lua a grey block shows: long code is cut short.
pub(super) fn shown_code(code: &str) -> String {
    let lines: Vec<&str> = code.lines().collect();
    if lines.len() <= CODE_LINES {
        return code.to_owned();
    }
    let mut shown = lines[..CODE_LINES - 1].join(
        "
",
    );
    shown.push_str(&format!(
        "
-- … {} more lines (switch to Code to see them)",
        lines.len() - (CODE_LINES - 1)
    ));
    shown
}

pub(super) fn label(text: &str) -> Part<'static> {
    Part::Label(text.to_owned())
}

pub(super) fn object(target: &mut ObjectRef, filter: Filter) -> Part<'_> {
    Part::Slot(target.as_expr_mut(), SlotKind::Object(filter))
}

pub(super) fn class_of(objects: &[ObjectInfo], target: &ObjectRef) -> Option<ClassName> {
    let path = target.as_path()?;
    objects
        .iter()
        .find(|object| object.path == path)
        .map(|object| object.class)
}

/// A value in a Luau block: a slot, or a function's parameters and a mouth
/// for its blocks.
pub(super) fn push_value<'a>(
    value: &'a mut Expression,
    parts: &mut Vec<Part<'a>>,
    mouths: &mut Vec<Section<'a>>,
) {
    match value {
        Expression::Closure { params, body, .. } => {
            parts.push(label("function"));
            parts.push(Part::Params(params));
            mouths.push(Section::Mouth(body));
        }
        value => parts.push(Part::Slot(value, SlotKind::Any)),
    }
}

/// Values in a row, with commas between them.
pub(super) fn push_values<'a>(
    values: &'a mut [Expression],
    parts: &mut Vec<Part<'a>>,
    mouths: &mut Vec<Section<'a>>,
) {
    for (index, value) in values.iter_mut().enumerate() {
        if index > 0 {
            parts.push(label(","));
        }
        push_value(value, parts, mouths);
    }
}

/// A row, then the mouths of the functions in it.
pub(super) fn row_and_mouths<'a>(
    parts: Vec<Part<'a>>,
    mouths: Vec<Section<'a>>,
) -> Vec<Section<'a>> {
    let mut sections = vec![Section::Row(parts)];
    sections.extend(mouths);
    sections
}

/// What a Luau block shows, top to bottom.
pub(super) fn luau_sections(kind: &mut BlockKind) -> Vec<Section<'_>> {
    use Part::{Slot, Text};
    use Section::{Mouth, Row};
    let mut parts = Vec::new();
    let mut mouths = Vec::new();
    match kind {
        BlockKind::RunScript { .. } => vec![Row(vec![label(tr("when script runs"))])],
        BlockKind::OnSignal {
            signal,
            method,
            params,
            ..
        } => vec![Row(vec![
            label(tr_ctx("block", "when")),
            Slot(signal, SlotKind::Any),
            Part::Choice(method, &axcenity_blocks::SIGNAL_METHODS),
            label(tr("gives")),
            Text(params),
        ])],
        BlockKind::Connect {
            signal,
            method,
            params,
            body,
        } => vec![
            Row(vec![
                label(tr_ctx("block", "when")),
                Slot(signal, SlotKind::Any),
                Part::Choice(method, &axcenity_blocks::SIGNAL_METHODS),
                label(tr("gives")),
                Text(params),
            ]),
            Mouth(body),
        ],
        // A long comment (`--[[ … ]]`) shows its Lua; switch to Code to change it.
        BlockKind::Comment { text } if comment_body(text).is_none() => {
            vec![Row(vec![Part::Code(shown_code(text))])]
        }
        BlockKind::Comment { text } => vec![Row(vec![Part::Note(text)])],
        BlockKind::Local { names, values } => {
            parts.push(label("local"));
            parts.push(Text(names));
            if !values.is_empty() {
                parts.push(label("="));
                push_values(values, &mut parts, &mut mouths);
            }
            row_and_mouths(parts, mouths)
        }
        BlockKind::Assign { targets, values } => {
            for target in targets {
                parts.push(Slot(target, SlotKind::Any));
            }
            parts.push(label("="));
            push_values(values, &mut parts, &mut mouths);
            row_and_mouths(parts, mouths)
        }
        BlockKind::CompoundAssign { target, op, value } => vec![Row(vec![
            Slot(target, SlotKind::Any),
            Part::Choice(op, &axcenity_blocks::LUA_COMPOUND_OPS),
            label("="),
            Slot(value, SlotKind::Any),
        ])],
        BlockKind::CallFunction { function, args } => {
            parts.push(Slot(function, SlotKind::Any));
            parts.push(label("("));
            push_values(args, &mut parts, &mut mouths);
            parts.push(label(")"));
            row_and_mouths(parts, mouths)
        }
        BlockKind::CallMethod {
            object,
            method,
            args,
        } => {
            parts.push(Slot(object, SlotKind::Any));
            parts.push(label(":"));
            parts.push(Text(method));
            parts.push(label("("));
            push_values(args, &mut parts, &mut mouths);
            parts.push(label(")"));
            row_and_mouths(parts, mouths)
        }
        BlockKind::DefineFunction {
            name,
            local,
            params,
            generics,
            returns,
            attributes,
            body,
        } => {
            let mut row = Vec::new();
            if !attributes.is_empty() {
                row.push(label(attributes));
            }
            row.push(label(if *local { "local function" } else { "function" }));
            row.push(Text(name));
            if !generics.is_empty() {
                row.push(label(generics));
            }
            row.push(label("("));
            row.push(Text(params));
            row.push(label(")"));
            if !returns.is_empty() {
                row.push(label(returns));
            }
            vec![Row(row), Mouth(body)]
        }
        BlockKind::While { condition, body } => vec![
            Row(vec![
                label("while"),
                Slot(condition, SlotKind::Condition),
                label("do"),
            ]),
            Mouth(body),
        ],
        BlockKind::RepeatLoop { body, condition } => vec![
            Row(vec![label("repeat")]),
            Mouth(body),
            Row(vec![label("until"), Slot(condition, SlotKind::Condition)]),
        ],
        BlockKind::NumericFor {
            variable,
            start,
            stop,
            step,
            body,
        } => {
            let mut row = vec![
                label("for"),
                Text(variable),
                label("="),
                Slot(start, SlotKind::Any),
                label(","),
                Slot(stop, SlotKind::Any),
            ];
            if let Some(step) = step {
                row.push(label(","));
                row.push(Slot(step, SlotKind::Any));
            }
            row.push(label("do"));
            vec![Row(row), Mouth(body)]
        }
        BlockKind::GenericFor {
            names,
            values,
            body,
        } => {
            parts.push(label("for"));
            parts.push(Text(names));
            parts.push(label("in"));
            push_values(values, &mut parts, &mut mouths);
            parts.push(label("do"));
            let mut sections = vec![Row(parts), Mouth(body)];
            sections.extend(mouths);
            sections
        }
        BlockKind::DoBlock { body } => vec![Row(vec![label("do")]), Mouth(body)],
        BlockKind::Break => vec![Row(vec![label("break")])],
        BlockKind::Continue => vec![Row(vec![label("continue")])],
        BlockKind::Return { values } => {
            parts.push(label("return"));
            push_values(values, &mut parts, &mut mouths);
            row_and_mouths(parts, mouths)
        }
        _ => Vec::new(),
    }
}

/// What a block shows, top to bottom. An event block's own body isn't
/// here: it's the stack under it.
pub(super) fn sections<'a>(kind: &'a mut BlockKind, objects: &[ObjectInfo]) -> Vec<Section<'a>> {
    use Part::{Key, Property, Slot, Variable};
    use Section::{Mouth, Row};
    match kind {
        BlockKind::WhenStarted { .. } => {
            vec![Row(vec![label(tr("when script starts"))])]
        }
        BlockKind::WhenTouched {
            part,
            filter,
            filter_value,
            cooldown,
            ..
        } => {
            if filter.is_empty() {
                *filter = "Any Part".to_owned();
            }
            if filter == "Tagged / Named..." && filter_value.is_none() {
                *filter_value = Some(Expression::Text {
                    value: String::new(),
                });
            } else if filter != "Tagged / Named..." && filter_value.is_some() {
                *filter_value = None;
            }
            let mut row = vec![
                label(tr_ctx("block", "when")),
                object(part, Filter::Parts),
                label(tr("is touched")),
                Part::Choice(filter, &axcenity_blocks::TOUCH_FILTERS),
            ];
            if let Some(fv) = filter_value {
                row.push(Slot(fv, SlotKind::Text));
            }
            if let Some(cd) = cooldown {
                row.push(label(tr("cooldown")));
                row.push(Slot(cd, SlotKind::Number));
                row.push(label("s"));
            }
            vec![Row(row)]
        }
        BlockKind::WhenTouchEnds {
            part,
            filter,
            filter_value,
            ..
        } => {
            if filter.is_empty() {
                *filter = "Any Part".to_owned();
            }
            if filter == "Tagged / Named..." && filter_value.is_none() {
                *filter_value = Some(Expression::Text {
                    value: String::new(),
                });
            } else if filter != "Tagged / Named..." && filter_value.is_some() {
                *filter_value = None;
            }
            let mut row = vec![
                label(tr_ctx("block", "when")),
                object(part, Filter::Parts),
                label(tr("touch ends")),
                Part::Choice(filter, &axcenity_blocks::TOUCH_FILTERS),
            ];
            if let Some(fv) = filter_value {
                row.push(Slot(fv, SlotKind::Text));
            }
            vec![Row(row)]
        }
        BlockKind::WhenKeyPressed { key, .. } => {
            vec![Row(vec![
                label(tr_ctx("block", "when")),
                Key(key),
                label(tr("key pressed")),
            ])]
        }
        BlockKind::WhenKeyReleased { key, .. } => {
            vec![Row(vec![
                label(tr_ctx("block", "when")),
                Key(key),
                label(tr("key released")),
            ])]
        }
        BlockKind::WhenPlayerJoins { .. } => vec![Row(vec![label(tr("when player joins"))])],
        BlockKind::WhenPlayerLeaves { .. } => vec![Row(vec![label(tr("when player leaves"))])],
        BlockKind::WhenCharacterSpawns { .. } => {
            vec![Row(vec![label(tr("when character spawns"))])]
        }
        BlockKind::WhenPlayerDies { .. } => vec![Row(vec![label(tr("when player dies"))])],
        BlockKind::WhenChildAdded { target, .. } => vec![Row(vec![
            label(tr("when child added to")),
            object(target, Filter::Places),
        ])],
        BlockKind::WhenChildRemoved { target, .. } => vec![Row(vec![
            label(tr("when child removed from")),
            object(target, Filter::Places),
        ])],
        BlockKind::WhenClock { moment, hour, .. } => {
            let time = moment == "Time";
            let mut parts = vec![
                label(tr("when the clock reaches")),
                Part::Choice(moment, &axcenity_blocks::CLOCK_MOMENTS),
            ];
            // A time of day, as an hour from 0 to 24 (18.5 is 6:30 PM).
            if time {
                parts.push(Slot(hour, SlotKind::Number));
            }
            vec![Row(parts)]
        }
        BlockKind::WhenTagAdded { tag, .. } => vec![Row(vec![
            label(tr("when tag")),
            Slot(tag, SlotKind::Text),
            label(tr("added")),
        ])],
        BlockKind::WhenTagRemoved { tag, .. } => vec![Row(vec![
            label(tr("when tag")),
            Slot(tag, SlotKind::Text),
            label(tr("removed")),
        ])],
        BlockKind::WhenRemoteFires { remote, side, .. } => {
            if side.is_empty() {
                *side = "Server (OnServerEvent)".to_owned();
            }
            vec![Row(vec![
                label(tr("when remote")),
                object(remote, Filter::Any),
                label(tr("fires on")),
                Part::Choice(side, &axcenity_blocks::REMOTE_SIDES),
            ])]
        }
        BlockKind::Disconnect { connection } => vec![Row(vec![
            label(tr("disconnect")),
            Slot(connection, SlotKind::Any),
        ])],
        BlockKind::WhenClicked { button, .. } => vec![Row(vec![
            label(tr_ctx("block", "when")),
            object(button, Filter::Buttons),
            label(tr("is clicked")),
        ])],
        BlockKind::WhenMouseEnters { element, .. } => vec![Row(vec![
            label(tr("when mouse enters")),
            object(element, Filter::Gui),
        ])],
        BlockKind::WhenMouseLeaves { element, .. } => vec![Row(vec![
            label(tr("when mouse leaves")),
            object(element, Filter::Gui),
        ])],
        BlockKind::WhenValueChanged { widget, .. } => vec![Row(vec![
            label(tr_ctx("block", "when")),
            object(widget, Filter::Widgets),
            label(tr("value changes")),
        ])],
        BlockKind::EveryFrame { .. } => vec![Row(vec![label(tr("every frame"))])],
        BlockKind::BeforePhysics { .. } => {
            vec![Row(vec![label(tr("every frame, before physics"))])]
        }
        BlockKind::BeforeRender { .. } => vec![Row(vec![label(tr("every frame, before drawing"))])],
        BlockKind::WhenEventFired { event, .. } => vec![Row(vec![
            label(tr("when event")),
            Part::Name(event, NameKind::Bindable, STORAGE_PATH.to_owned()),
            label(tr("fires")),
        ])],
        BlockKind::FireEvent { event, data } => {
            let mut row = vec![
                label(tr("fire event")),
                Part::Name(event, NameKind::Bindable, STORAGE_PATH.to_owned()),
            ];
            if let Some(payload) = data {
                row.push(label(tr("with")));
                row.push(Slot(payload, SlotKind::Any));
            }
            vec![Row(row)]
        }
        BlockKind::WhenSoundEnded { sound, .. } => vec![Row(vec![
            label(tr_ctx("block", "when")),
            object(sound, Filter::Sounds),
            label(tr("ends")),
        ])],
        BlockKind::WhenCutsceneFinished { sequence, .. } => vec![Row(vec![
            label(tr("when cutscene")),
            object(sequence, Filter::Sequences),
            label(tr("finishes")),
        ])],
        BlockKind::WhenConnectionFails { .. } => {
            vec![Row(vec![label(tr("when connection fails"))])]
        }
        BlockKind::WhenChatMessageReceived { .. } => {
            vec![Row(vec![label(tr("when chat message received"))])]
        }
        BlockKind::WhenStateChanged { animator, .. } => vec![Row(vec![
            label(tr_ctx("block", "when")),
            object(animator, Filter::Animators),
            label(tr("changes state")),
        ])],
        BlockKind::WhenAnimationEvent {
            animator, event, ..
        } => {
            let path = animator.as_path().unwrap_or("").to_owned();
            vec![Row(vec![
                label(tr_ctx("block", "when")),
                object(animator, Filter::Animators),
                label(tr("reaches event")),
                Part::Name(event, NameKind::Event, path),
            ])]
        }
        BlockKind::WhenAnimationFinished {
            animator,
            animation,
            ..
        } => vec![Row(vec![
            label(tr("when animation")),
            object(animation, Filter::Animations),
            label(tr("finishes on")),
            object(animator, Filter::Animators),
        ])],
        BlockKind::SetAnimatorBool {
            animator,
            parameter,
            value,
        } => {
            let path = animator.as_path().unwrap_or("").to_owned();
            vec![Row(vec![
                label(tr("set")),
                Part::Name(parameter, NameKind::Bool, path),
                label(tr_ctx("block", "of")),
                object(animator, Filter::Animators),
                label(tr_ctx("block", "to")),
                Slot(value, SlotKind::Truth),
            ])]
        }
        BlockKind::SetAnimatorNumber {
            animator,
            parameter,
            value,
        } => {
            let path = animator.as_path().unwrap_or("").to_owned();
            vec![Row(vec![
                label(tr("set")),
                Part::Name(parameter, NameKind::Number, path),
                label(tr_ctx("block", "of")),
                object(animator, Filter::Animators),
                label(tr_ctx("block", "to")),
                Slot(value, SlotKind::Number),
            ])]
        }
        BlockKind::SetAnimatorLayerWeight {
            animator,
            layer,
            weight,
            seconds,
        } => {
            let path = animator.as_path().unwrap_or("").to_owned();
            vec![Row(vec![
                label(tr("set layer")),
                Part::Name(layer, NameKind::Layer, path),
                label(tr_ctx("block", "of")),
                object(animator, Filter::Animators),
                label(tr_ctx("block", "to")),
                Slot(weight, SlotKind::Number),
                label(tr("over")),
                Slot(seconds, SlotKind::Number),
                label(tr("seconds")),
            ])]
        }
        BlockKind::SetAnimatorTrigger {
            animator,
            parameter,
        } => {
            let path = animator.as_path().unwrap_or("").to_owned();
            vec![Row(vec![
                label(tr("set trigger")),
                Part::Name(parameter, NameKind::Trigger, path),
                label(tr_ctx("block", "of")),
                object(animator, Filter::Animators),
            ])]
        }
        BlockKind::ResetAnimatorTrigger {
            animator,
            parameter,
        } => {
            let path = animator.as_path().unwrap_or("").to_owned();
            vec![Row(vec![
                label(tr("reset trigger")),
                Part::Name(parameter, NameKind::Trigger, path),
                label(tr_ctx("block", "of")),
                object(animator, Filter::Animators),
            ])]
        }
        BlockKind::PlayAnimatorState { animator, state } => {
            let path = animator.as_path().unwrap_or("").to_owned();
            vec![Row(vec![
                label(tr("play state")),
                Part::Name(state, NameKind::State, path),
                label(tr_ctx("block", "of")),
                object(animator, Filter::Animators),
            ])]
        }
        BlockKind::PlayAnimation {
            animator,
            animation,
            fade_time,
            speed,
            weight,
            wait_until_done,
        } => {
            let mut row = vec![
                label(tr("play animation")),
                object(animation, Filter::Animations),
                label(tr("on")),
                object(animator, Filter::Animators),
            ];
            if let Some(f) = fade_time {
                row.push(label(tr("fade")));
                row.push(Slot(f, SlotKind::Number));
            }
            if let Some(s) = speed {
                row.push(label(tr("speed")));
                row.push(Slot(s, SlotKind::Number));
            }
            if let Some(w) = weight {
                row.push(label(tr("weight")));
                row.push(Slot(w, SlotKind::Number));
            }
            if *wait_until_done {
                row.push(label(tr("and wait")));
            }
            vec![Row(row)]
        }
        BlockKind::StopAnimation {
            animator,
            animation,
            fade_time,
        } => {
            let mut row = vec![label(tr("stop"))];
            if let Some(anim) = animation {
                row.push(object(anim, Filter::Animations));
            } else {
                row.push(label(tr("all animations")));
            }
            row.push(label(tr("on")));
            row.push(object(animator, Filter::Animators));
            if let Some(f) = fade_time {
                row.push(label(tr("fade")));
                row.push(Slot(f, SlotKind::Number));
            }
            vec![Row(row)]
        }
        BlockKind::SetAnimatorSpeed { animator, speed } => vec![Row(vec![
            label(tr("set speed of")),
            object(animator, Filter::Animators),
            label(tr_ctx("block", "to")),
            Slot(speed, SlotKind::Number),
        ])],
        BlockKind::SetIkTarget {
            ik_control,
            target,
            weight,
        } => {
            let mut row = vec![
                label(tr("set IK")),
                object(ik_control, Filter::IkControls),
                label(tr("target to")),
                object(target, Filter::Any),
            ];
            if let Some(w) = weight {
                row.push(label(tr("weight")));
                row.push(Slot(w, SlotKind::Number));
            }
            vec![Row(row)]
        }
        BlockKind::SetRagdollEnabled { ragdoll, enabled } => vec![Row(vec![
            label(tr("set ragdoll")),
            object(ragdoll, Filter::Ragdolls),
            label(tr("enabled")),
            Slot(enabled, SlotKind::Truth),
        ])],
        BlockKind::Tween {
            target,
            property,
            value,
            seconds,
            style,
            direction,
            repeat_count,
            reverses,
            wait_until_done,
            completed,
        } => {
            let class = class_of(objects, target);
            let mut row2 = vec![
                label(tr("over")),
                Slot(seconds, SlotKind::Number),
                label(tr("seconds")),
                Part::Choice(style, &axcenity_blocks::EASING_STYLES),
                Part::Choice(direction, &axcenity_blocks::EASING_DIRECTIONS),
            ];
            if let Some(rep) = repeat_count {
                row2.push(label(tr("repeat")));
                row2.push(Slot(rep, SlotKind::Number));
            }
            if *reverses {
                row2.push(label(tr("reverses")));
            }
            if *wait_until_done {
                row2.push(label(tr("and wait")));
            }
            let mut out = vec![
                Row(vec![
                    label(tr("tween")),
                    Property(property, class),
                    label(tr_ctx("block", "of")),
                    object(target, Filter::Any),
                    label(tr_ctx("block", "to")),
                    Slot(value, SlotKind::Any),
                ]),
                Row(row2),
            ];
            if !completed.is_empty() {
                out.push(Row(vec![label(tr("when done"))]));
                out.push(Mouth(completed));
            }
            out
        }
        BlockKind::SlideIn {
            target,
            from,
            seconds,
            wait_until_done,
            completed,
        } => {
            let mut row = vec![
                label(tr("slide")),
                object(target, Filter::Gui),
                label(tr("in from")),
                Part::Choice(from, &axcenity_blocks::SLIDE_EDGES),
                label(tr("over")),
                Slot(seconds, SlotKind::Number),
                label(tr("seconds")),
            ];
            if *wait_until_done {
                row.push(label(tr("and wait")));
            }
            if completed.is_empty() {
                vec![Row(row)]
            } else {
                vec![
                    Row(row),
                    Row(vec![label(tr("when done"))]),
                    Mouth(completed),
                ]
            }
        }
        BlockKind::SlideOut {
            target,
            to,
            seconds,
            wait_until_done,
            completed,
        } => {
            let mut row = vec![
                label(tr("slide")),
                object(target, Filter::Gui),
                label(tr("out to")),
                Part::Choice(to, &axcenity_blocks::SLIDE_EDGES),
                label(tr("over")),
                Slot(seconds, SlotKind::Number),
                label(tr("seconds")),
            ];
            if *wait_until_done {
                row.push(label(tr("and wait")));
            }
            if completed.is_empty() {
                vec![Row(row)]
            } else {
                vec![
                    Row(row),
                    Row(vec![label(tr("when done"))]),
                    Mouth(completed),
                ]
            }
        }
        BlockKind::FadeIn {
            target,
            seconds,
            wait_until_done,
            completed,
        } => {
            let mut row = vec![
                label(tr("fade")),
                object(target, Filter::Any),
                label(tr("in over")),
                Slot(seconds, SlotKind::Number),
                label(tr("seconds")),
            ];
            if *wait_until_done {
                row.push(label(tr("and wait")));
            }
            if completed.is_empty() {
                vec![Row(row)]
            } else {
                vec![
                    Row(row),
                    Row(vec![label(tr("when done"))]),
                    Mouth(completed),
                ]
            }
        }
        BlockKind::FadeOut {
            target,
            seconds,
            wait_until_done,
            completed,
        } => {
            let mut row = vec![
                label(tr("fade")),
                object(target, Filter::Any),
                label(tr("out over")),
                Slot(seconds, SlotKind::Number),
                label(tr("seconds")),
            ];
            if *wait_until_done {
                row.push(label(tr("and wait")));
            }
            if completed.is_empty() {
                vec![Row(row)]
            } else {
                vec![
                    Row(row),
                    Row(vec![label(tr("when done"))]),
                    Mouth(completed),
                ]
            }
        }
        BlockKind::TweenPivot {
            target,
            position,
            duration,
            easing,
            direction,
            wait_until_done,
            completed,
        } => {
            let mut row = vec![
                label(tr("tween pivot of")),
                object(target, Filter::Any),
                label(tr_ctx("block", "to")),
                Slot(position, SlotKind::Vector),
                label(tr("over")),
                Slot(duration, SlotKind::Number),
                label("s"),
                Part::Choice(easing, &axcenity_blocks::EASING_STYLES),
                Part::Choice(direction, &axcenity_blocks::EASING_DIRECTIONS),
            ];
            if *wait_until_done {
                row.push(label(tr("and wait")));
            }
            if completed.is_empty() {
                vec![Row(row)]
            } else {
                vec![
                    Row(row),
                    Row(vec![label(tr("when done"))]),
                    Mouth(completed),
                ]
            }
        }
        BlockKind::PulseScale {
            target,
            scale,
            duration,
            wait_until_done,
        } => {
            let mut row = vec![
                label(tr("pulse scale of")),
                object(target, Filter::Any),
                label(tr("by")),
                Slot(scale, SlotKind::Number),
                label(tr("over")),
                Slot(duration, SlotKind::Number),
                label("s"),
            ];
            if *wait_until_done {
                row.push(label(tr("and wait")));
            }
            vec![Row(row)]
        }
        BlockKind::CancelTween { tween } => {
            vec![Row(vec![
                label(tr("cancel tween")),
                object(tween, Filter::Any),
            ])]
        }
        BlockKind::Unattached { .. } => Vec::new(),
        BlockKind::Wait { seconds } => vec![Row(vec![
            label(tr("wait")),
            Slot(seconds, SlotKind::Number),
            label(tr("seconds")),
        ])],
        BlockKind::WaitUntil { condition } => vec![Row(vec![
            label(tr("wait until")),
            Slot(condition, SlotKind::Condition),
        ])],
        BlockKind::Repeat { count, body } => vec![
            Row(vec![
                label(tr("repeat")),
                Slot(count, SlotKind::Number),
                label(tr("times")),
            ]),
            Mouth(body),
        ],
        BlockKind::Forever { body } => vec![Row(vec![label(tr("forever"))]), Mouth(body)],
        BlockKind::ForEachChild {
            target,
            variable,
            body,
        } => vec![
            Row(vec![
                label(tr("for each")),
                Variable(variable),
                label(tr("in")),
                object(target, Filter::Places),
            ]),
            Mouth(body),
        ],
        BlockKind::ForEachPartInRadius {
            center,
            radius,
            variable,
            ignore,
            body,
            ..
        } => {
            let mut row = vec![
                label(tr("for each part")),
                Variable(variable),
                label(tr("within")),
                Slot(radius, SlotKind::Number),
                label(tr("units of")),
                Slot(center, SlotKind::Vector),
            ];
            if let Some(ign) = ignore {
                row.push(label(tr("ignoring")));
                row.push(Slot(ign, SlotKind::Any));
            }
            vec![Row(row), Mouth(body)]
        }
        BlockKind::ForEachPartTouching {
            target,
            variable,
            ignore,
            body,
            ..
        } => {
            let mut row = vec![
                label(tr("for each part")),
                Variable(variable),
                label(tr("touching")),
                object(target, Filter::Parts),
            ];
            if let Some(ign) = ignore {
                row.push(label(tr("ignoring")));
                row.push(Slot(ign, SlotKind::Any));
            }
            vec![Row(row), Mouth(body)]
        }
        BlockKind::DestroyAfter { target, seconds } => vec![Row(vec![
            label(tr("destroy")),
            object(target, Filter::Any),
            label(tr("after")),
            Slot(seconds, SlotKind::Number),
            label(tr("seconds")),
        ])],
        BlockKind::WaitForEvent { target, event } => {
            let path = target.as_path().unwrap_or("").to_owned();
            vec![Row(vec![
                label(tr("wait until")),
                object(target, Filter::Any),
                Part::Name(event, NameKind::Signal, path),
                label(tr("fires")),
            ])]
        }
        BlockKind::WaitForChild {
            target,
            name,
            timeout,
        } => {
            let path = target.as_path().unwrap_or("").to_owned();
            let mut row = vec![
                label(tr("wait for child")),
                Part::Name(name, NameKind::Child, path),
                label(tr("in")),
                object(target, Filter::Places),
            ];
            if let Some(secs) = timeout {
                row.push(label(tr("timeout")));
                row.push(Slot(secs, SlotKind::Number));
                row.push(label("s"));
            }
            vec![Row(row)]
        }
        BlockKind::ForRange {
            start,
            end,
            step,
            body,
        } => vec![
            Row(vec![
                label(tr("for i from")),
                Slot(start, SlotKind::Number),
                label(tr_ctx("block", "to")),
                Slot(end, SlotKind::Number),
                label(tr("step")),
                Slot(step, SlotKind::Number),
            ]),
            Mouth(body),
        ],
        BlockKind::ForEachInList { list, body } => vec![
            Row(vec![
                label(tr("for each item in")),
                Slot(list, SlotKind::Any),
            ]),
            Mouth(body),
        ],
        BlockKind::ForEachTagged { tag, body } => vec![
            Row(vec![
                label(tr("for each tagged")),
                Slot(tag, SlotKind::Text),
            ]),
            Mouth(body),
        ],
        BlockKind::Sequence { branches } => {
            let mut out = vec![Row(vec![label(tr("sequence"))])];
            for (index, branch) in branches.iter_mut().enumerate() {
                if index > 0 {
                    out.push(Row(vec![Part::Label(tr_args(
                        "then {index}",
                        &[("index", &index)],
                    ))]));
                }
                out.push(Mouth(branch));
            }
            out
        }
        BlockKind::CooldownGate { cooldown, body } => vec![
            Row(vec![
                label(tr("do once / cooldown")),
                Slot(cooldown, SlotKind::Number),
                label("s"),
            ]),
            Mouth(body),
        ],
        BlockKind::SpawnAsync { delay, body } => vec![
            Row(vec![
                label(tr("spawn async after")),
                Slot(delay, SlotKind::Number),
                label("s"),
            ]),
            Mouth(body),
        ],
        BlockKind::RepeatUntil { condition, body } => vec![
            Row(vec![
                label(tr("repeat until")),
                Slot(condition, SlotKind::Condition),
            ]),
            Mouth(body),
        ],
        BlockKind::If { condition, body } => vec![
            Row(vec![
                label(tr("if")),
                Slot(condition, SlotKind::Condition),
                label(tr("then")),
            ]),
            Mouth(body),
        ],
        BlockKind::IfElse {
            condition,
            then_body,
            else_body,
        } => vec![
            Row(vec![
                label(tr("if")),
                Slot(condition, SlotKind::Condition),
                label(tr("then")),
            ]),
            Mouth(then_body),
            Row(vec![label(tr("else"))]),
            Mouth(else_body),
        ],
        BlockKind::StopScript => vec![Row(vec![label(tr("stop this script"))])],
        BlockKind::DestroyScript => vec![Row(vec![label(tr("destroy / stop script"))])],
        BlockKind::MoveTo { target, position } => vec![Row(vec![
            label(tr("move")),
            object(target, Filter::Parts),
            label(tr_ctx("block", "to")),
            Slot(position, SlotKind::Vector),
        ])],
        BlockKind::MoveBy { target, offset } => vec![Row(vec![
            label(tr("move")),
            object(target, Filter::Parts),
            label(tr("by")),
            Slot(offset, SlotKind::Vector),
        ])],
        BlockKind::LookAt { target, position } => vec![Row(vec![
            label(tr("turn")),
            object(target, Filter::Parts),
            label(tr("to look at")),
            Slot(position, SlotKind::Vector),
        ])],
        BlockKind::MoveForward { target, distance } => vec![Row(vec![
            label(tr("move")),
            object(target, Filter::Parts),
            label(tr("forward by")),
            Slot(distance, SlotKind::Number),
        ])],
        BlockKind::TurnTo {
            target,
            orientation,
        } => vec![Row(vec![
            label(tr("turn")),
            object(target, Filter::Parts),
            label(tr_ctx("block", "to")),
            Slot(orientation, SlotKind::Vector),
            label(tr("degrees")),
        ])],
        BlockKind::TurnBy {
            target,
            rotation,
            space,
        } => vec![Row(vec![
            label(tr("turn")),
            object(target, Filter::Parts),
            label(tr("by")),
            Slot(rotation, SlotKind::Vector),
            label(tr("degrees in")),
            Part::Choice(space, &axcenity_blocks::SPACE_MODES),
            label(tr("space")),
        ])],
        BlockKind::SlideTo {
            target,
            position,
            duration,
            easing,
            wait_until_done,
            completed,
        } => {
            let mut row = vec![
                label(tr("slide")),
                object(target, Filter::Parts),
                label(tr_ctx("block", "to")),
                Slot(position, SlotKind::Vector),
                label(tr("over")),
                Slot(duration, SlotKind::Number),
                label("s"),
                Part::Choice(easing, &axcenity_blocks::EASING_STYLES),
            ];
            if *wait_until_done {
                row.push(label(tr("(wait)")));
            }
            vec![Row(row), Mouth(completed)]
        }
        BlockKind::RotateTo {
            target,
            rotation,
            duration,
            easing,
            wait_until_done,
            completed,
        } => {
            let mut row = vec![
                label(tr("rotate")),
                object(target, Filter::Parts),
                label(tr_ctx("block", "to")),
                Slot(rotation, SlotKind::Vector),
                label(tr("over")),
                Slot(duration, SlotKind::Number),
                label("s"),
                Part::Choice(easing, &axcenity_blocks::EASING_STYLES),
            ];
            if *wait_until_done {
                row.push(label(tr("(wait)")));
            }
            vec![Row(row), Mouth(completed)]
        }
        BlockKind::SetGravity { target, multiplier } => vec![Row(vec![
            label(tr("set gravity of")),
            object(target, Filter::Parts),
            label(tr_ctx("block", "to")),
            Slot(multiplier, SlotKind::Number),
            label("×"),
        ])],
        BlockKind::SetAngularVelocity { target, velocity } => vec![Row(vec![
            label(tr("set angular velocity of")),
            object(target, Filter::Parts),
            label(tr_ctx("block", "to")),
            Slot(velocity, SlotKind::Vector),
        ])],
        BlockKind::LaunchPart {
            target,
            direction,
            speed,
        } => vec![Row(vec![
            label(tr("launch")),
            object(target, Filter::Parts),
            label(tr("along")),
            Slot(direction, SlotKind::Vector),
            label(tr("at speed")),
            Slot(speed, SlotKind::Number),
        ])],
        BlockKind::WhenAgentSenses { agent, sense, .. } => vec![Row(vec![
            label(tr_ctx("block", "when")),
            object(agent, Filter::Agents),
            label(tr("senses the player by")),
            Part::Choice(sense, &axcenity_blocks::SENSES),
        ])],
        BlockKind::WhenAgentLosesPlayer { agent, sense, .. } => vec![Row(vec![
            label(tr_ctx("block", "when")),
            object(agent, Filter::Agents),
            label(tr("loses the player by")),
            Part::Choice(sense, &axcenity_blocks::SENSES),
        ])],
        BlockKind::WhenAgentArrives { agent, .. } => vec![Row(vec![
            label(tr_ctx("block", "when")),
            object(agent, Filter::Agents),
            label(tr("arrives")),
        ])],
        BlockKind::WhenSplineReached {
            follower, which, ..
        } => vec![Row(vec![
            label(tr_ctx("block", "when")),
            object(follower, Filter::SplineFollowers),
            label(tr("reaches the")),
            Part::Choice(which, &axcenity_blocks::SPLINE_ENDS),
        ])],
        BlockKind::ControlSpline { follower, action } => vec![Row(vec![
            Part::Choice(action, &axcenity_blocks::SPLINE_ACTIONS),
            label(tr("spline")),
            object(follower, Filter::SplineFollowers),
        ])],
        BlockKind::SetSplineSpeed { follower, speed } => vec![Row(vec![
            label(tr("set spline speed of")),
            object(follower, Filter::SplineFollowers),
            label(tr_ctx("block", "to")),
            Slot(speed, SlotKind::Number),
        ])],
        BlockKind::Patrol { agent, spline } => vec![Row(vec![
            label(tr("patrol")),
            object(agent, Filter::Agents),
            label(tr("along")),
            object(spline, Filter::Splines),
        ])],
        BlockKind::PlaceOnSpline {
            target,
            spline,
            distance,
        } => vec![Row(vec![
            label(tr("put")),
            object(target, Filter::Any),
            label(tr("on")),
            object(spline, Filter::Splines),
            label(tr_ctx("block", "at")),
            Slot(distance, SlotKind::Number),
            label(tr("units")),
        ])],
        BlockKind::WhenPromptTriggered {
            prompt, cooldown, ..
        } => {
            let mut row = vec![
                label(tr("when prompt")),
                object(prompt, Filter::Prompts),
                label(tr("is triggered")),
            ];
            if let Some(cd) = cooldown {
                row.push(label(tr("cooldown")));
                row.push(Slot(cd, SlotKind::Number));
                row.push(label("s"));
            }
            vec![Row(row)]
        }
        BlockKind::WhenPartClicked {
            detector, cooldown, ..
        } => {
            let mut row = vec![
                label(tr_ctx("block", "when")),
                object(detector, Filter::ClickDetectors),
                label(tr("is clicked")),
            ];
            if let Some(cd) = cooldown {
                row.push(label(tr("cooldown")));
                row.push(Slot(cd, SlotKind::Number));
                row.push(label("s"));
            }
            vec![Row(row)]
        }
        BlockKind::WhenCommandRun {
            command,
            help,
            admin_only,
            ..
        } => {
            let mut row = vec![
                label(tr("when console command")),
                Slot(command, SlotKind::Text),
                label(tr("is run, help")),
                Slot(help, SlotKind::Text),
            ];
            if let Some(admin) = admin_only {
                row.push(label(tr("admin only")));
                row.push(Slot(admin, SlotKind::Truth));
            }
            vec![Row(row)]
        }
        BlockKind::WhenPropertyChanged {
            target, property, ..
        } => {
            let class = class_of(objects, target);
            vec![Row(vec![
                label(tr_ctx("block", "when")),
                Property(property, class),
                label(tr_ctx("block", "of")),
                object(target, Filter::Any),
                label(tr("changes")),
            ])]
        }
        BlockKind::WhenAttributeChanged {
            target, attribute, ..
        } => {
            let path = target.as_path().unwrap_or("").to_owned();
            vec![Row(vec![
                label(tr("when attribute")),
                Part::Name(attribute, NameKind::Attribute, path),
                label(tr_ctx("block", "of")),
                object(target, Filter::Any),
                label(tr("changes")),
            ])]
        }
        BlockKind::WhenSeatOccupied { seat, .. } => vec![Row(vec![
            label(tr("when someone sits on")),
            object(seat, Filter::Seats),
        ])],
        BlockKind::WhenSeatVacated { seat, .. } => vec![Row(vec![
            label(tr("when someone leaves")),
            object(seat, Filter::Seats),
        ])],
        BlockKind::SitInSeat { seat, controller } => vec![Row(vec![
            label(tr("sit in")),
            object(seat, Filter::Seats),
            label(tr("controller")),
            object(controller, Filter::Controllers),
        ])],
        BlockKind::LeaveSeat { controller } => vec![Row(vec![
            label(tr("make")),
            object(controller, Filter::Controllers),
            label(tr("leave the seat")),
        ])],
        BlockKind::SetDestination { agent, position } => vec![Row(vec![
            label(tr("walk")),
            object(agent, Filter::Agents),
            label(tr_ctx("block", "to")),
            Slot(position, SlotKind::Vector),
        ])],
        BlockKind::FollowTarget { agent, target } => vec![Row(vec![
            label(tr("have")),
            object(agent, Filter::Agents),
            label(tr("follow")),
            object(target, Filter::Any),
        ])],
        BlockKind::StopAgent { agent } => vec![Row(vec![
            label(tr("stop agent")),
            object(agent, Filter::Agents),
        ])],
        BlockKind::SetVelocity { agent, velocity } => vec![Row(vec![
            label(tr("set agent velocity of")),
            object(agent, Filter::Agents),
            label(tr_ctx("block", "to")),
            Slot(velocity, SlotKind::Vector),
        ])],
        BlockKind::SetAnchored { target, anchored } => vec![Row(vec![
            label(tr("set")),
            object(target, Filter::Parts),
            label(tr("anchored to")),
            Slot(anchored, SlotKind::Truth),
        ])],
        BlockKind::PushWithForce { target, force } => vec![Row(vec![
            label(tr("push")),
            object(target, Filter::Parts),
            label(tr("with force")),
            Slot(force, SlotKind::Vector),
        ])],
        BlockKind::SetPartVelocity { target, velocity } => vec![Row(vec![
            label(tr("set velocity of")),
            object(target, Filter::Parts),
            label(tr_ctx("block", "to")),
            Slot(velocity, SlotKind::Vector),
        ])],
        BlockKind::SetFriction { target, friction } => vec![Row(vec![
            label(tr("set friction of")),
            object(target, Filter::Parts),
            label(tr_ctx("block", "to")),
            Slot(friction, SlotKind::Number),
        ])],
        BlockKind::SetColor { target, color } => vec![Row(vec![
            label(tr("set color of")),
            object(target, Filter::Parts),
            label(tr_ctx("block", "to")),
            Slot(color, SlotKind::Color),
        ])],
        BlockKind::SetText { target, text } => vec![Row(vec![
            label(tr("set text of")),
            object(target, Filter::Texts),
            label(tr_ctx("block", "to")),
            Slot(text, SlotKind::Text),
        ])],
        BlockKind::Show { target } => {
            vec![Row(vec![label(tr("show")), object(target, Filter::Gui)])]
        }
        BlockKind::Hide { target } => {
            vec![Row(vec![label(tr("hide")), object(target, Filter::Gui)])]
        }
        BlockKind::ShowPage { layout, page } => vec![Row(vec![
            label(tr("show page")),
            Slot(page, SlotKind::Text),
            label(tr_ctx("block", "of")),
            object(layout, Filter::PageLayouts),
        ])],
        BlockKind::ScrollTo { target, x, y } => vec![Row(vec![
            label(tr("scroll")),
            object(target, Filter::ScrollingFrames),
            label(tr("to x")),
            Slot(x, SlotKind::Number),
            label("y"),
            Slot(y, SlotKind::Number),
        ])],
        BlockKind::SetValue { target, value } => {
            // A Slider's and a ProgressBar's value is a number, a Toggle's
            // true or false, and a Dropdown's an option's text.
            let kind = match class_of(objects, target) {
                Some(ClassName::Slider | ClassName::ProgressBar) => SlotKind::Number,
                Some(ClassName::Toggle) => SlotKind::Truth,
                Some(ClassName::Dropdown) => SlotKind::Text,
                _ => SlotKind::Any,
            };
            vec![Row(vec![
                label(tr("set value of")),
                object(target, Filter::Widgets),
                label(tr_ctx("block", "to")),
                Slot(value, kind),
            ])]
        }
        BlockKind::SetProperty {
            target,
            property,
            value,
        } => {
            let class = class_of(objects, target);
            vec![Row(vec![
                label(tr("set")),
                Property(property, class),
                label(tr_ctx("block", "of")),
                object(target, Filter::Any),
                label(tr_ctx("block", "to")),
                Slot(value, SlotKind::Any),
            ])]
        }
        BlockKind::SetAttribute {
            target,
            attribute,
            value,
        } => {
            let path = target.as_path().unwrap_or("").to_owned();
            vec![Row(vec![
                label(tr("set attribute")),
                Part::Name(attribute, NameKind::Attribute, path),
                label(tr_ctx("block", "of")),
                object(target, Filter::Any),
                label(tr_ctx("block", "to")),
                Slot(value, SlotKind::Any),
            ])]
        }
        BlockKind::PlaySound {
            target,
            pitch,
            wait_until_done,
        } => {
            let mut row = vec![label(tr("play sound")), object(target, Filter::Sounds)];
            if let Some(p) = pitch {
                row.push(label(tr("pitch")));
                row.push(Slot(p, SlotKind::Number));
            }
            if *wait_until_done {
                row.push(label(tr("and wait")));
            }
            vec![Row(row)]
        }
        BlockKind::PlaySoundAtPosition {
            target,
            position,
            volume,
            pitch,
        } => {
            let mut row = vec![
                label(tr("play sound")),
                object(target, Filter::Sounds),
                label(tr_ctx("block", "at")),
                Slot(position, SlotKind::Vector),
            ];
            if let Some(v) = volume {
                row.push(label(tr("vol")));
                row.push(Slot(v, SlotKind::Number));
            }
            if let Some(p) = pitch {
                row.push(label(tr("pitch")));
                row.push(Slot(p, SlotKind::Number));
            }
            vec![Row(row)]
        }
        BlockKind::PlayCutscene { sequence } => {
            vec![Row(vec![
                label(tr("play cutscene")),
                object(sequence, Filter::Sequences),
            ])]
        }
        BlockKind::PauseCutscene { sequence } => {
            vec![Row(vec![
                label(tr("pause cutscene")),
                object(sequence, Filter::Sequences),
            ])]
        }
        BlockKind::ResumeCutscene { sequence } => {
            vec![Row(vec![
                label(tr("resume cutscene")),
                object(sequence, Filter::Sequences),
            ])]
        }
        BlockKind::StopCutscene { sequence } => {
            vec![Row(vec![
                label(tr("stop cutscene")),
                object(sequence, Filter::Sequences),
            ])]
        }
        BlockKind::StopSound { target } => {
            vec![Row(vec![
                label(tr("stop sound")),
                object(target, Filter::Sounds),
            ])]
        }
        BlockKind::PauseSound { target } => {
            vec![Row(vec![
                label(tr("pause sound")),
                object(target, Filter::Sounds),
            ])]
        }
        BlockKind::ResumeSound { target } => {
            vec![Row(vec![
                label(tr("resume sound")),
                object(target, Filter::Sounds),
            ])]
        }
        BlockKind::SetVolume { target, volume } => vec![Row(vec![
            label(tr("set volume of")),
            object(target, Filter::Sounds),
            label(tr_ctx("block", "to")),
            Slot(volume, SlotKind::Number),
        ])],
        BlockKind::FadeVolume {
            target,
            volume,
            duration,
            wait_until_done,
        } => {
            let mut row = vec![
                label(tr("fade volume of")),
                object(target, Filter::Sounds),
                label(tr_ctx("block", "to")),
                Slot(volume, SlotKind::Number),
                label(tr("over")),
                Slot(duration, SlotKind::Number),
                label("s"),
            ];
            if *wait_until_done {
                row.push(label(tr("and wait")));
            }
            vec![Row(row)]
        }
        BlockKind::SetSoundPitch { target, pitch } => vec![Row(vec![
            label(tr("set pitch of")),
            object(target, Filter::Sounds),
            label(tr_ctx("block", "to")),
            Slot(pitch, SlotKind::Number),
        ])],
        BlockKind::SetSoundLooping { target, looped } => vec![Row(vec![
            label(tr("set looping of")),
            object(target, Filter::Sounds),
            label(tr_ctx("block", "to")),
            Slot(looped, SlotKind::Truth),
        ])],
        BlockKind::SetSoundTime { target, time } => vec![Row(vec![
            label(tr("seek")),
            object(target, Filter::Sounds),
            label(tr_ctx("block", "to")),
            Slot(time, SlotKind::Number),
            label("s"),
        ])],
        BlockKind::SetVariable { name, value } => vec![Row(vec![
            label(tr("set")),
            Variable(name),
            label(tr_ctx("block", "to")),
            Slot(value, SlotKind::Any),
        ])],
        BlockKind::ChangeVariable { name, by } => vec![Row(vec![
            label(tr("change")),
            Variable(name),
            label(tr("by")),
            Slot(by, SlotKind::Number),
        ])],
        BlockKind::ListCreate { name, items } => {
            let mut row = vec![label(tr("create list")), Variable(name)];
            if !items.is_empty() {
                row.push(label(tr("with")));
                for (index, item) in items.iter_mut().enumerate() {
                    if index > 0 {
                        row.push(label(","));
                    }
                    row.push(Slot(item, SlotKind::Any));
                }
            }
            vec![Row(row)]
        }
        BlockKind::ListAdd { list, value } => vec![Row(vec![
            label(tr("add")),
            Slot(value, SlotKind::Any),
            label(tr("to list")),
            Slot(list, SlotKind::Any),
        ])],
        BlockKind::ListInsert { list, index, value } => vec![Row(vec![
            label(tr("insert")),
            Slot(value, SlotKind::Any),
            label(tr_ctx("block", "at")),
            Slot(index, SlotKind::Number),
            label(tr("of list")),
            Slot(list, SlotKind::Any),
        ])],
        BlockKind::ListRemoveIndex { list, index } => vec![Row(vec![
            label(tr("remove item")),
            Slot(index, SlotKind::Number),
            label(tr("of list")),
            Slot(list, SlotKind::Any),
        ])],
        BlockKind::ListRemoveValue { list, value } => vec![Row(vec![
            label(tr("remove")),
            Slot(value, SlotKind::Any),
            label(tr("from list")),
            Slot(list, SlotKind::Any),
        ])],
        BlockKind::ListClear { list } => {
            vec![Row(vec![
                label(tr("clear list")),
                Slot(list, SlotKind::Any),
            ])]
        }
        BlockKind::Print { value } => {
            vec![Row(vec![label(tr("print")), Slot(value, SlotKind::Any)])]
        }
        BlockKind::Destroy { target } => {
            vec![Row(vec![label(tr("destroy")), object(target, Filter::Any)])]
        }
        BlockKind::CloneInto {
            target,
            parent,
            count,
            position,
            offset_per_clone,
            per_clone_positions,
        } => {
            let mut rows = vec![Row(vec![
                label(tr("clone")),
                object(target, Filter::Any),
                label(tr_ctx("block", "into")),
                object(parent, Filter::Places),
            ])];
            let mut row2 = Vec::new();
            if let Some(count) = count {
                row2.push(label(tr("count")));
                row2.push(Slot(count, SlotKind::Number));
            }
            if let Some(position) = position {
                row2.push(label(tr_ctx("block", "at")));
                row2.push(Slot(position, SlotKind::Vector));
            }
            if !row2.is_empty() {
                rows.push(Row(row2));
            }
            let mut row3 = Vec::new();
            if let Some(offset) = offset_per_clone {
                row3.push(label(tr("offset")));
                row3.push(Slot(offset, SlotKind::Vector));
            }
            if let Some(positions) = per_clone_positions {
                row3.push(label(tr("positions")));
                row3.push(Slot(positions, SlotKind::Any));
            }
            if !row3.is_empty() {
                rows.push(Row(row3));
            }
            rows
        }
        BlockKind::SaveSlot { slot } => vec![Row(vec![
            label(tr("save game to slot")),
            Slot(slot, SlotKind::Number),
        ])],
        BlockKind::LoadSlot { slot } => vec![Row(vec![
            label(tr("load game from slot")),
            Slot(slot, SlotKind::Number),
        ])],
        BlockKind::DeleteSlot { slot } => vec![Row(vec![
            label(tr("delete save slot")),
            Slot(slot, SlotKind::Number),
        ])],
        BlockKind::ForEachRow { table, body } => vec![
            Row(vec![
                label(tr("for each row in")),
                Part::Name(table, NameKind::DataTable, STORAGE_PATH.to_owned()),
            ]),
            Mouth(body),
        ],
        BlockKind::SetCheckpoint { checkpoint } => vec![Row(vec![
            label(tr("set checkpoint to")),
            object(checkpoint, Filter::Checkpoints),
        ])],
        BlockKind::RestoreCheckpoint => vec![Row(vec![label(tr("go back to checkpoint"))])],
        BlockKind::LoadLevel { level, spawn } => vec![Row(vec![
            label(tr("load level")),
            Slot(level, SlotKind::Text),
            label(tr_ctx("block", "at")),
            Slot(spawn, SlotKind::Text),
        ])],
        BlockKind::AddLevel { level } => {
            vec![Row(vec![
                label(tr("add level")),
                Slot(level, SlotKind::Text),
            ])]
        }
        BlockKind::RemoveLevel { level } => vec![Row(vec![
            label(tr("remove level")),
            Slot(level, SlotKind::Text),
        ])],
        BlockKind::HostGame { port } => vec![Row(vec![
            label(tr("host game on port")),
            Slot(port, SlotKind::Number),
        ])],
        BlockKind::JoinGame { address } => vec![Row(vec![
            label(tr("join game at")),
            Slot(address, SlotKind::Text),
        ])],
        BlockKind::LeaveGame => vec![Row(vec![label(tr("leave game"))])],
        BlockKind::InviteSteamFriends => vec![Row(vec![label(tr("invite Steam friends"))])],
        BlockKind::SetNetworkOwner { target, owner } => vec![Row(vec![
            label(tr("let")),
            Slot(owner, SlotKind::Any),
            label(tr("simulate")),
            object(target, Filter::Parts),
        ])],
        BlockKind::SetNetworkOwnershipAuto { target } => vec![Row(vec![
            label(tr("let the nearest player simulate")),
            object(target, Filter::Parts),
        ])],
        BlockKind::SendChatMessage { text } => vec![Row(vec![
            label(tr("send chat message")),
            Slot(text, SlotKind::Text),
        ])],
        BlockKind::ShowSystemMessage { text } => vec![Row(vec![
            label(tr("show system message")),
            Slot(text, SlotKind::Text),
        ])],
        BlockKind::WhenLayerChanged { data_layer, .. } => vec![Row(vec![
            label(tr("when layer")),
            Part::Text(data_layer),
            label(tr("changes")),
        ])],
        BlockKind::SetLayerActive { data_layer, active } => vec![Row(vec![
            label(tr("set layer")),
            Part::Text(data_layer),
            label(tr("active")),
            Slot(active, SlotKind::Truth),
        ])],
        BlockKind::RequestStreamAround { player, position } => vec![Row(vec![
            label(tr("load for")),
            Slot(player, SlotKind::Any),
            label(tr("around")),
            Slot(position, SlotKind::Vector),
        ])],
        BlockKind::WhenStreamedIn { target, .. } => vec![Row(vec![
            label(tr_ctx("block", "when")),
            object(target, Filter::Parts),
            label(tr("streams in")),
        ])],
        BlockKind::WhenStreamedOut { target, .. } => vec![Row(vec![
            label(tr_ctx("block", "when")),
            object(target, Filter::Parts),
            label(tr("streams out")),
        ])],
        BlockKind::KickPlayer { player, reason } => vec![Row(vec![
            label(tr("kick")),
            Slot(player, SlotKind::Any),
            label(tr("because")),
            Slot(reason, SlotKind::Text),
        ])],
        BlockKind::SetLanguage { language } => vec![Row(vec![
            label(tr("set language to")),
            Slot(language, SlotKind::Text),
        ])],
        BlockKind::SetCameraType { camera_type } => vec![Row(vec![
            label(tr("set camera to")),
            Part::Choice(camera_type, &axcenity_blocks::CAMERA_TYPES),
        ])],
        BlockKind::PointCameraAt { position } => vec![Row(vec![
            label(tr("point camera at")),
            Slot(position, SlotKind::Vector),
        ])],
        BlockKind::ShakeCamera { intensity, seconds } => vec![Row(vec![
            label(tr("shake camera by")),
            Slot(intensity, SlotKind::Number),
            label(tr_ctx("block", "for")),
            Slot(seconds, SlotKind::Number),
            label(tr("seconds")),
        ])],
        BlockKind::SpawnDecal {
            texture,
            position,
            facing,
            size,
            seconds,
        } => vec![
            Row(vec![
                label(tr("spawn decal")),
                Slot(texture, SlotKind::Text),
                label(tr_ctx("block", "at")),
                Slot(position, SlotKind::Vector),
                label(tr("facing")),
                Slot(facing, SlotKind::Vector),
            ]),
            Row(vec![
                label(tr("size")),
                Slot(size, SlotKind::Number),
                label(tr("fading after")),
                Slot(seconds, SlotKind::Number),
                label(tr("seconds")),
            ]),
        ],
        BlockKind::SetToneMapping { curve } => vec![Row(vec![
            label(tr("set tone mapping to")),
            Part::Choice(curve, &axcenity_blocks::TONE_MAPPINGS),
        ])],
        BlockKind::SetClockTime { time, duration } => {
            let mut row = vec![
                label(tr("set time of day to")),
                Part::Slot(time, SlotKind::Number),
                label(tr("hours")),
            ];
            if let Some(dur) = duration {
                row.push(label(tr("over")));
                row.push(Part::Slot(dur, SlotKind::Number));
                row.push(label("s"));
            }
            vec![Row(row)]
        }
        BlockKind::SetAtmosphere {
            property,
            value,
            duration,
        } => {
            let mut row = vec![
                label(tr("set atmosphere")),
                Part::Choice(property, &axcenity_blocks::ATMOSPHERE_NUMBERS),
                label(tr_ctx("block", "to")),
                Part::Slot(value, SlotKind::Number),
            ];
            if let Some(dur) = duration {
                row.push(label(tr("over")));
                row.push(Part::Slot(dur, SlotKind::Number));
                row.push(label("s"));
            }
            vec![Row(row)]
        }
        BlockKind::ApplyWeatherPreset { preset, duration } => {
            let mut row = vec![
                label(tr("set weather to")),
                Part::Choice(preset, &axcenity_blocks::WEATHER_PRESETS),
            ];
            if let Some(dur) = duration {
                row.push(label(tr("over")));
                row.push(Part::Slot(dur, SlotKind::Number));
                row.push(label("s"));
            }
            vec![Row(row)]
        }
        BlockKind::TransitionEnvironment { preset, duration } => {
            let mut row = vec![
                label(tr("change environment to")),
                Part::Slot(preset, SlotKind::Text),
            ];
            if let Some(dur) = duration {
                row.push(label(tr("over")));
                row.push(Part::Slot(dur, SlotKind::Number));
                row.push(label("s"));
            }
            vec![Row(row)]
        }
        BlockKind::ShapeTerrain {
            operation,
            position,
            radius,
            amount,
        } => vec![
            Row(vec![
                Part::Choice(operation, &axcenity_blocks::TERRAIN_SHAPES),
                label(tr("terrain at")),
                Part::Slot(position, SlotKind::Vector),
            ]),
            Row(vec![
                label(tr("radius")),
                Part::Slot(radius, SlotKind::Number),
                label(tr("by")),
                Part::Slot(amount, SlotKind::Number),
            ]),
        ],
        BlockKind::EditTerrainArea {
            operation,
            position,
            radius,
        } => vec![
            Row(vec![
                Part::Choice(operation, &axcenity_blocks::TERRAIN_AREA_EDITS),
                label(tr_ctx("block", "at")),
                Part::Slot(position, SlotKind::Vector),
            ]),
            Row(vec![
                label(tr("radius")),
                Part::Slot(radius, SlotKind::Number),
            ]),
        ],
        BlockKind::ToggleVisibility { target } => vec![Row(vec![
            label(tr("toggle visibility of")),
            object(target, Filter::Any),
        ])],
        BlockKind::SetTransparency {
            target,
            transparency,
        } => vec![Row(vec![
            label(tr("set transparency of")),
            object(target, Filter::Any),
            label(tr_ctx("block", "to")),
            Part::Slot(transparency, SlotKind::Number),
        ])],
        BlockKind::SetMaterial { target, material } => vec![Row(vec![
            label(tr("set material of")),
            object(target, Filter::Parts),
            label(tr_ctx("block", "to")),
            Part::Choice(material, &axcenity_blocks::MATERIALS),
        ])],
        BlockKind::EmitParticles { target, count } => vec![Row(vec![
            label(tr("emit particles from")),
            object(target, Filter::Any),
            label(tr("count")),
            Part::Slot(count, SlotKind::Number),
        ])],
        BlockKind::SetEffectEnabled { target, enabled } => vec![Row(vec![
            label(tr("set effect")),
            object(target, Filter::Any),
            label(tr("enabled")),
            Part::Slot(enabled, SlotKind::Truth),
        ])],
        BlockKind::SetLightingProperty { property, value } => vec![Row(vec![
            label(tr("set lighting")),
            Part::Choice(property, &axcenity_blocks::LIGHTING_PROPERTIES),
            label(tr_ctx("block", "to")),
            Part::Slot(value, SlotKind::Any),
        ])],
        BlockKind::SetPostProcessing {
            effect,
            property,
            value,
        } => {
            let props = axcenity_blocks::post_processing_properties(effect);
            if !props.contains(&property.as_str())
                && let Some(first) = props.first()
            {
                *property = (*first).to_owned();
            }
            vec![Row(vec![
                label(tr("set")),
                Part::Choice(effect, &axcenity_blocks::POST_PROCESSING_EFFECTS),
                Part::Choice(property, props),
                label(tr_ctx("block", "to")),
                Part::Slot(value, SlotKind::Any),
            ])]
        }
        BlockKind::TweenProperty {
            target,
            property,
            value,
            duration,
            easing,
            wait_until_done,
            completed,
        } => {
            let mut row = vec![
                label(tr("tween")),
                Part::Property(property, class_of(objects, target)),
                label(tr_ctx("block", "of")),
                object(target, Filter::Any),
                label(tr_ctx("block", "to")),
                Part::Slot(value, SlotKind::Any),
                label(tr("over")),
                Part::Slot(duration, SlotKind::Number),
                label("s"),
                Part::Choice(easing, &axcenity_blocks::EASING_STYLES),
            ];
            if *wait_until_done {
                row.push(label(tr("and wait")));
            }
            if completed.is_empty() {
                vec![Row(row)]
            } else {
                vec![
                    Row(row),
                    Row(vec![label(tr("when done"))]),
                    Section::Mouth(completed),
                ]
            }
        }
        BlockKind::SetImage { target, image } => vec![Row(vec![
            label(tr("set image of")),
            object(target, Filter::Any),
            label(tr_ctx("block", "to")),
            Part::Slot(image, SlotKind::Text),
        ])],
        BlockKind::SetGraphicsQuality { quality } => vec![Row(vec![
            label(tr("set graphics quality to")),
            Part::Choice(quality, &axcenity_blocks::GRAPHICS_QUALITIES),
        ])],
        BlockKind::SetGraphicsOption {
            setting,
            choice,
            value,
        } => {
            if axcenity_blocks::GRAPHICS_NUMBERS.contains(&setting.as_str()) {
                let v = value.get_or_insert_with(|| Expression::Number { value: 1.0 });
                vec![Row(vec![
                    label(tr("set graphics")),
                    Part::Choice(setting, &axcenity_blocks::ALL_GRAPHICS_SETTINGS),
                    label(tr_ctx("block", "to")),
                    Part::Slot(v, SlotKind::Number),
                ])]
            } else {
                *value = None;
                let choices = axcenity_blocks::graphics_choices(setting);
                if !choices.contains(&choice.as_str())
                    && let Some(first) = choices.first()
                {
                    *choice = (*first).to_owned();
                }
                vec![Row(vec![
                    label(tr("set graphics")),
                    Part::Choice(setting, &axcenity_blocks::ALL_GRAPHICS_SETTINGS),
                    label(tr_ctx("block", "to")),
                    Part::Choice(choice, choices),
                ])]
            }
        }
        BlockKind::SetGraphicsNumber { setting, value } => vec![Row(vec![
            label(tr("set graphics")),
            Part::Choice(setting, &axcenity_blocks::GRAPHICS_NUMBERS),
            label(tr_ctx("block", "to")),
            Part::Slot(value, SlotKind::Number),
        ])],
        BlockKind::Code { code } | BlockKind::TopCode { code } => {
            vec![Row(vec![label("Lua"), Part::Code(shown_code(code))])]
        }
        BlockKind::RunScript { .. }
        | BlockKind::OnSignal { .. }
        | BlockKind::Connect { .. }
        | BlockKind::Comment { .. }
        | BlockKind::Local { .. }
        | BlockKind::Assign { .. }
        | BlockKind::CompoundAssign { .. }
        | BlockKind::CallFunction { .. }
        | BlockKind::CallMethod { .. }
        | BlockKind::DefineFunction { .. }
        | BlockKind::While { .. }
        | BlockKind::RepeatLoop { .. }
        | BlockKind::NumericFor { .. }
        | BlockKind::GenericFor { .. }
        | BlockKind::DoBlock { .. }
        | BlockKind::Break
        | BlockKind::Continue
        | BlockKind::Return { .. } => luau_sections(kind),
    }
}

/// Arguments in a row, with commas between them.
pub(super) fn push_slots<'a>(values: &'a mut [Expression], parts: &mut Vec<Part<'a>>) {
    for (index, value) in values.iter_mut().enumerate() {
        if index > 0 {
            parts.push(label(","));
        }
        parts.push(Part::Slot(value, SlotKind::Any));
    }
}

/// What a reporter shows. Its slots are in the order of
/// [`Expression::children_mut`].
pub(super) fn reporter_parts<'a>(
    expression: &'a mut Expression,
    objects: &[ObjectInfo],
) -> Vec<Part<'a>> {
    use Part::{Key, Property, Slot};
    match expression {
        Expression::Variable { name } => vec![Part::Label(name.clone())],
        Expression::BlockOutput { name, .. } => vec![Part::Label(name.clone())],
        Expression::ListItem { list, index } => vec![
            label(tr("item")),
            Slot(index, SlotKind::Number),
            label(tr_ctx("block", "of")),
            Slot(list, SlotKind::Any),
        ],
        Expression::ListLength { list } => vec![label(tr("length of")), Slot(list, SlotKind::Any)],
        Expression::ListContains { list, value } => vec![
            Slot(list, SlotKind::Any),
            label(tr("contains")),
            Slot(value, SlotKind::Any),
        ],
        Expression::Math { op, left, right } => vec![
            Slot(left, SlotKind::Any),
            Part::Math(op),
            Slot(right, SlotKind::Any),
        ],
        Expression::Function { function, value } => vec![
            Part::Function(function),
            label(tr_ctx("block", "of")),
            Slot(value, SlotKind::Number),
        ],
        Expression::Random { min, max } => vec![
            label(tr("random integer")),
            Slot(min, SlotKind::Number),
            label(tr_ctx("block", "to")),
            Slot(max, SlotKind::Number),
        ],
        Expression::RandomNumber { min, max } => vec![
            label(tr("random decimal")),
            Slot(min, SlotKind::Number),
            label(tr_ctx("block", "to")),
            Slot(max, SlotKind::Number),
        ],
        Expression::Lerp { from, to, alpha } => vec![
            label(tr("lerp")),
            Slot(from, SlotKind::Any),
            label(tr_ctx("block", "to")),
            Slot(to, SlotKind::Any),
            label(tr("by")),
            Slot(alpha, SlotKind::Number),
        ],
        Expression::MakeVector3 { x, y, z } => vec![
            label("vector ("),
            Slot(x, SlotKind::Number),
            label(","),
            Slot(y, SlotKind::Number),
            label(","),
            Slot(z, SlotKind::Number),
            label(")"),
        ],
        Expression::VectorAxis { axis, vector } => vec![
            Part::Choice(axis, &axcenity_blocks::VECTOR_AXES),
            label(tr_ctx("block", "of")),
            Slot(vector, SlotKind::Vector),
        ],
        Expression::Distance { from, to } => vec![
            label(tr("distance")),
            Slot(from, SlotKind::Vector),
            label(tr_ctx("block", "to")),
            Slot(to, SlotKind::Vector),
        ],
        Expression::Direction { from, to } => vec![
            label(tr("direction")),
            Slot(from, SlotKind::Vector),
            label(tr_ctx("block", "to")),
            Slot(to, SlotKind::Vector),
        ],
        Expression::Magnitude { vector } => {
            vec![label(tr("magnitude of")), Slot(vector, SlotKind::Vector)]
        }
        Expression::Clamp { value, min, max } => vec![
            label(tr("clamp")),
            Slot(value, SlotKind::Number),
            label(tr("between")),
            Slot(min, SlotKind::Number),
            label(tr("and")),
            Slot(max, SlotKind::Number),
        ],
        Expression::MinMax { op, left, right } => vec![
            Part::Choice(op, &axcenity_blocks::MIN_MAX_OPS),
            label(tr_ctx("block", "of")),
            Slot(left, SlotKind::Number),
            label(tr("and")),
            Slot(right, SlotKind::Number),
        ],
        Expression::StringLength { text } => {
            vec![label(tr("length of text")), Slot(text, SlotKind::Text)]
        }
        Expression::StringContains { text, substring } => vec![
            Slot(text, SlotKind::Text),
            label(tr("contains")),
            Slot(substring, SlotKind::Text),
        ],
        Expression::FormatNumber { value, decimals } => vec![
            label(tr("format")),
            Slot(value, SlotKind::Number),
            label(tr_ctx("block", "to")),
            Slot(decimals, SlotKind::Number),
            label(tr("decimals")),
        ],
        Expression::MakeColorRgb { r, g, b } => vec![
            label("rgb ("),
            Slot(r, SlotKind::Number),
            label(","),
            Slot(g, SlotKind::Number),
            label(","),
            Slot(b, SlotKind::Number),
            label(")"),
        ],
        Expression::MakeColorHsv { h, s, v } => vec![
            label("hsv ("),
            Slot(h, SlotKind::Number),
            label(","),
            Slot(s, SlotKind::Number),
            label(","),
            Slot(v, SlotKind::Number),
            label(")"),
        ],
        Expression::AnimatorNewState => vec![label(tr("new state"))],
        Expression::AnimatorPreviousState => vec![label(tr("previous state"))],
        Expression::AnimationEventName => vec![label(tr("event name"))],
        Expression::ConnectionFailureReason => vec![label(tr("failure reason"))],
        Expression::ChangedLayerName => vec![label(tr("layer name"))],
        Expression::ChangedLayerActive => vec![label(tr("layer is active"))],
        Expression::ChatMessageText => vec![label(tr("chat message"))],
        Expression::ChatMessageSender => vec![label(tr("chat sender"))],
        Expression::IsHost => vec![label(tr("is host"))],
        Expression::IsConnected => vec![label(tr("is connected"))],
        Expression::SlotExists { slot } => {
            vec![
                label(tr("save slot")),
                Slot(slot, SlotKind::Number),
                label(tr("exists")),
            ]
        }
        Expression::DataTableRowCount { table } => vec![
            label(tr("number of rows in")),
            Part::Name(table, NameKind::DataTable, STORAGE_PATH.to_owned()),
        ],
        Expression::Join { left, right } => vec![
            label(tr("join")),
            Slot(left, SlotKind::Text),
            Slot(right, SlotKind::Text),
        ],
        Expression::Compare { op, left, right } => vec![
            Slot(left, SlotKind::Any),
            Part::Compare(op),
            Slot(right, SlotKind::Any),
        ],
        Expression::Logic { op, left, right } => vec![
            Slot(left, SlotKind::Condition),
            Part::Logic(op),
            Slot(right, SlotKind::Condition),
        ],
        Expression::Not { value } => vec![label(tr("not")), Slot(value, SlotKind::Condition)],
        Expression::Property { target, property } => {
            let class = class_of(objects, target);
            vec![
                Property(property, class),
                label(tr_ctx("block", "of")),
                object(target, Filter::Any),
            ]
        }
        Expression::Attribute { target, attribute } => {
            let path = target.as_path().unwrap_or("").to_owned();
            vec![
                label(tr("attribute")),
                Part::Name(attribute, NameKind::Attribute, path),
                label(tr_ctx("block", "of")),
                object(target, Filter::Any),
            ]
        }
        Expression::SoundProperty { target, property } => vec![
            Part::Choice(property, &axcenity_blocks::SOUND_PROPERTIES),
            label(tr("of sound")),
            object(target, Filter::Sounds),
        ],
        Expression::Raycast {
            origin,
            direction,
            output,
            ignore,
        } => {
            if output.is_empty() {
                *output = "Result".to_owned();
            }
            let mut parts = vec![
                label(tr("raycast")),
                Part::Choice(output, &axcenity_blocks::RAYCAST_OUTPUTS),
                label(tr("from")),
                Slot(origin, SlotKind::Vector),
                label(tr("along")),
                Slot(direction, SlotKind::Vector),
            ];
            if let Some(ig) = ignore {
                parts.push(label(tr("ignoring")));
                parts.push(object(ig, Filter::Any));
            }
            parts
        }
        Expression::RaycastIgnoring {
            origin,
            direction,
            ignore,
        } => vec![
            label(tr("raycast from")),
            Slot(origin, SlotKind::Vector),
            label(tr("along")),
            Slot(direction, SlotKind::Vector),
            label(tr("ignoring")),
            object(ignore, Filter::Any),
        ],
        Expression::TouchingPart => vec![label(tr("touching part"))],
        Expression::TriggeringPlayer => vec![label(tr("triggering player"))],
        Expression::CommandArgs => vec![label(tr("command args"))],
        Expression::DeltaTime => vec![label(tr("delta time"))],
        Expression::PartUnderMouse => vec![label(tr("part under mouse"))],
        Expression::MouseHitPosition => vec![label(tr("mouse hit position"))],
        Expression::CameraPosition => vec![label(tr("camera position"))],
        Expression::CameraLookDirection => vec![label(tr("camera look direction"))],
        Expression::NearestPlayerTo { position } => {
            vec![
                label(tr("nearest player to")),
                Slot(position, SlotKind::Vector),
            ]
        }
        Expression::PlayerOfPart { part } => {
            vec![label(tr("player of")), object(part, Filter::Parts)]
        }
        Expression::PlayerIsAlive { player } => {
            vec![object(player, Filter::Any), label(tr("is alive"))]
        }
        Expression::ParentOf { target } => {
            vec![label(tr("parent of")), object(target, Filter::Any)]
        }
        Expression::ChildOf { name, target } => vec![
            label(tr("child")),
            Slot(name, SlotKind::Text),
            label(tr_ctx("block", "of")),
            object(target, Filter::Any),
        ],
        Expression::HasTag { target, tag } => vec![
            object(target, Filter::Any),
            label(tr("has tag")),
            Slot(tag, SlotKind::Text),
        ],
        Expression::GameTime => vec![label(tr("game time"))],
        Expression::KeyDown { key } => vec![label(tr("key")), Key(key), label(tr("pressed?"))],
        Expression::LayerActive { data_layer } => {
            vec![
                label(tr("layer")),
                Part::Text(data_layer),
                label(tr("is active")),
            ]
        }
        Expression::IsStreamedIn { value } => {
            vec![Slot(value, SlotKind::Any), label(tr("is streamed in"))]
        }
        Expression::IsA { value, class } => vec![
            Slot(value, SlotKind::Any),
            label(tr("is a")),
            Part::Choice(class, &axcenity_blocks::IS_A_CLASSES),
        ],
        Expression::AnimatorBool {
            animator,
            parameter,
        } => {
            let path = animator.as_path().unwrap_or("").to_owned();
            vec![
                Part::Name(parameter, NameKind::Bool, path),
                label(tr_ctx("block", "of")),
                object(animator, Filter::Animators),
            ]
        }
        Expression::AnimatorLayerWeight { animator, layer } => {
            let path = animator.as_path().unwrap_or("").to_owned();
            vec![
                label(tr("weight of layer")),
                Part::Name(layer, NameKind::Layer, path),
                label(tr_ctx("block", "of")),
                object(animator, Filter::Animators),
            ]
        }
        Expression::AnimatorNumber {
            animator,
            parameter,
        } => {
            let path = animator.as_path().unwrap_or("").to_owned();
            vec![
                Part::Name(parameter, NameKind::Number, path),
                label(tr_ctx("block", "of")),
                object(animator, Filter::Animators),
            ]
        }
        Expression::SplinePosition { spline, t } => vec![
            label(tr("point")),
            Slot(t, SlotKind::Number),
            label(tr("of the way along")),
            object(spline, Filter::Splines),
        ],
        Expression::SplineClosestDistance { spline, position } => vec![
            label(tr("distance along")),
            object(spline, Filter::Splines),
            label(tr("nearest")),
            Slot(position, SlotKind::Vector),
        ],
        Expression::DataRow { table, key } => vec![
            label(tr("row")),
            Slot(key, SlotKind::Text),
            label(tr("of table")),
            Part::Name(table, NameKind::DataTable, STORAGE_PATH.to_owned()),
        ],
        Expression::DataValue { column, row } => vec![
            label(tr("value of column")),
            Part::Name(column, NameKind::Column, STORAGE_PATH.to_owned()),
            label(tr("in row")),
            Slot(row, SlotKind::Any),
        ],
        Expression::Code { code } => vec![Part::Code(shown_code(code))],
        Expression::Field { object, name } => {
            vec![Slot(object, SlotKind::Any), label("."), Part::Text(name)]
        }
        Expression::Index { object, key } => vec![
            Slot(object, SlotKind::Any),
            label("["),
            Slot(key, SlotKind::Any),
            label("]"),
        ],
        Expression::Call { function, args } => {
            let mut parts = vec![Slot(function, SlotKind::Any), label("(")];
            push_slots(args, &mut parts);
            parts.push(label(")"));
            parts
        }
        Expression::MethodCall {
            object,
            method,
            args,
        } => {
            let mut parts = vec![
                Slot(object, SlotKind::Any),
                label(":"),
                Part::Text(method),
                label("("),
            ];
            push_slots(args, &mut parts);
            parts.push(label(")"));
            parts
        }
        Expression::Table { fields, .. } => {
            let mut parts = vec![label("{")];
            for (index, field) in fields.iter_mut().enumerate() {
                if index > 0 {
                    parts.push(label(","));
                }
                match field {
                    TableField::Named { name, value } => {
                        parts.push(Part::Text(name));
                        parts.push(label("="));
                        parts.push(Slot(value, SlotKind::Any));
                    }
                    TableField::Keyed { key, value } => {
                        parts.push(label("["));
                        parts.push(Slot(key, SlotKind::Any));
                        parts.push(label("] ="));
                        parts.push(Slot(value, SlotKind::Any));
                    }
                    TableField::Item { value } => parts.push(Slot(value, SlotKind::Any)),
                }
            }
            parts.push(label("}"));
            parts
        }
        Expression::Binary { op, left, right } => vec![
            Slot(left, SlotKind::Any),
            Part::Choice(op, &axcenity_blocks::LUA_BINARY_OPS),
            Slot(right, SlotKind::Any),
        ],
        Expression::Unary { op, value } => vec![
            Part::Choice(op, &axcenity_blocks::LUA_UNARY_OPS),
            Slot(value, SlotKind::Any),
        ],
        Expression::Paren { value } => {
            vec![label("("), Slot(value, SlotKind::Any), label(")")]
        }
        Expression::Interpolated {
            parts: texts,
            values,
        } => {
            let mut parts = Vec::new();
            let mut values = values.iter_mut();
            for text in texts {
                parts.push(Part::Text(text));
                if let Some(value) = values.next() {
                    parts.push(Slot(value, SlotKind::Any));
                }
            }
            parts
        }
        Expression::IfValue { parts: values } => {
            let count = values.len();
            let mut parts = Vec::new();
            for (index, value) in values.iter_mut().enumerate() {
                parts.push(label(if index + 1 == count {
                    tr("else")
                } else if index == 0 {
                    tr("if")
                } else if index % 2 == 0 {
                    tr("elseif")
                } else {
                    tr("then")
                }));
                parts.push(Slot(value, SlotKind::Any));
            }
            parts
        }
        Expression::Cast { value, annotation } => vec![
            Slot(value, SlotKind::Any),
            label("::"),
            Part::Text(annotation),
        ],
        // Values typed in aren't reporters, and are drawn as inputs.
        Expression::Number { .. }
        | Expression::Text { .. }
        | Expression::Boolean { .. }
        | Expression::Vector3 { .. }
        | Expression::Color3 { .. }
        | Expression::ObjectPath { .. }
        | Expression::Nil
        | Expression::Vararg
        | Expression::Name { .. }
        | Expression::Closure { .. } => Vec::new(),
    }
}
