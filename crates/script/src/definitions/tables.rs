use super::*;

/// A function or method as the definitions declare it.
pub(super) struct Function {
    pub(super) name: &'static str,
    pub(super) doc: &'static str,
    /// `(name, type)` pairs. A name ending in `?` may be left out.
    pub(super) params: &'static [(&'static str, &'static str)],
    pub(super) returns: &'static str,
}

pub(super) struct Field {
    pub(super) name: &'static str,
    pub(super) ty: &'static str,
    pub(super) doc: &'static str,
}

/// A type of value that isn't an Instance, such as `Vector3`, or an engine
/// object that isn't one, such as `InputService`.
pub(super) struct ValueType {
    pub(super) class: &'static str,
    pub(super) doc: &'static str,
    pub(super) fields: &'static [Field],
    /// Metamethods, declared as methods, such as `__add(self, other: Vector3): Vector3`.
    pub(super) operators: &'static [&'static str],
    pub(super) methods: &'static [Function],
}

/// A global table of functions, such as `Vector3` with `Vector3.new`.
pub(super) struct Library {
    pub(super) global: &'static str,
    pub(super) doc: &'static str,
    /// Values in the table, such as `Vector3.zero`.
    pub(super) constants: &'static [Field],
    pub(super) functions: &'static [Function],
}

pub(super) const VALUE_TYPES: &[ValueType] = &[
    ValueType {
        class: "Vector3",
        doc: "A position, size or direction in units. Y is up.",
        fields: &[
            Field {
                name: "X",
                ty: "number",
                doc: "The X component.",
            },
            Field {
                name: "Y",
                ty: "number",
                doc: "The Y component (up).",
            },
            Field {
                name: "Z",
                ty: "number",
                doc: "The Z component.",
            },
            Field {
                name: "Magnitude",
                ty: "number",
                doc: "The length of the vector.",
            },
            Field {
                name: "Unit",
                ty: "Vector3",
                doc: "The same direction with length 1 (the zero vector stays zero).",
            },
        ],
        operators: &[
            "__add(self, other: Vector3): Vector3",
            "__sub(self, other: Vector3): Vector3",
            "__mul(self, other: Vector3 | number): Vector3",
            "__div(self, other: Vector3 | number): Vector3",
            "__unm(self): Vector3",
        ],
        methods: &[
            Function {
                name: "Dot",
                doc: "The dot product: the lengths multiplied, times the cosine of the angle between them.",
                params: &[("other", "Vector3")],
                returns: "number",
            },
            Function {
                name: "Cross",
                doc: "A vector at right angles to both, as long as the area they span.",
                params: &[("other", "Vector3")],
                returns: "Vector3",
            },
            Function {
                name: "Lerp",
                doc: "The point `alpha` of the way from this vector to `goal` (0 is this one, 1 is `goal`).",
                params: &[("goal", "Vector3"), ("alpha", "number")],
                returns: "Vector3",
            },
            Function {
                name: "Angle",
                doc: "The angle to `other` in radians, from 0 to pi. With an `axis`, it's negative when turning to `other` goes clockwise looking down the axis.",
                params: &[("other", "Vector3"), ("axis?", "Vector3")],
                returns: "number",
            },
            Function {
                name: "FuzzyEq",
                doc: "Whether each component is within `epsilon` (left out: 0.00001) of `other`'s.",
                params: &[("other", "Vector3"), ("epsilon?", "number")],
                returns: "boolean",
            },
            Function {
                name: "Min",
                doc: "The smallest of each component of this and the other vectors.",
                params: &[("...", "Vector3")],
                returns: "Vector3",
            },
            Function {
                name: "Max",
                doc: "The largest of each component of this and the other vectors.",
                params: &[("...", "Vector3")],
                returns: "Vector3",
            },
            Function {
                name: "Abs",
                doc: "Each component without its sign.",
                params: &[],
                returns: "Vector3",
            },
            Function {
                name: "Floor",
                doc: "Each component rounded down.",
                params: &[],
                returns: "Vector3",
            },
            Function {
                name: "Ceil",
                doc: "Each component rounded up.",
                params: &[],
                returns: "Vector3",
            },
        ],
    },
    ValueType {
        class: "Vector2",
        doc: "A point or size on the screen, in pixels, such as a ScrollPanel's CanvasPosition.",
        fields: &[
            Field {
                name: "X",
                ty: "number",
                doc: "Across, in pixels.",
            },
            Field {
                name: "Y",
                ty: "number",
                doc: "Down, in pixels.",
            },
            Field {
                name: "Magnitude",
                ty: "number",
                doc: "The length of the vector.",
            },
        ],
        operators: &[
            "__add(self, other: Vector2): Vector2",
            "__sub(self, other: Vector2): Vector2",
            "__mul(self, other: Vector2 | number): Vector2",
            "__div(self, other: Vector2 | number): Vector2",
            "__unm(self): Vector2",
        ],
        methods: &[
            Function {
                name: "Dot",
                doc: "The dot product: the lengths multiplied, times the cosine of the angle between them.",
                params: &[("other", "Vector2")],
                returns: "number",
            },
            Function {
                name: "Lerp",
                doc: "The point `alpha` of the way from this vector to `goal` (0 is this one, 1 is `goal`).",
                params: &[("goal", "Vector2"), ("alpha", "number")],
                returns: "Vector2",
            },
            Function {
                name: "Angle",
                doc: "The angle to `other` in radians, from 0 to pi. Signed, it's negative when `other` is anticlockwise from this one on the screen.",
                params: &[("other", "Vector2"), ("isSigned?", "boolean")],
                returns: "number",
            },
            Function {
                name: "FuzzyEq",
                doc: "Whether each component is within `epsilon` (left out: 0.00001) of `other`'s.",
                params: &[("other", "Vector2"), ("epsilon?", "number")],
                returns: "boolean",
            },
            Function {
                name: "Min",
                doc: "The smallest of each component of this and the other vectors.",
                params: &[("...", "Vector2")],
                returns: "Vector2",
            },
            Function {
                name: "Max",
                doc: "The largest of each component of this and the other vectors.",
                params: &[("...", "Vector2")],
                returns: "Vector2",
            },
            Function {
                name: "Abs",
                doc: "Each component without its sign.",
                params: &[],
                returns: "Vector2",
            },
            Function {
                name: "Floor",
                doc: "Each component rounded down.",
                params: &[],
                returns: "Vector2",
            },
            Function {
                name: "Ceil",
                doc: "Each component rounded up.",
                params: &[],
                returns: "Vector2",
            },
        ],
    },
    ValueType {
        class: "Color",
        doc: "A color, with each channel from 0 to 1.",
        fields: &[
            Field {
                name: "R",
                ty: "number",
                doc: "Red, from 0 to 1.",
            },
            Field {
                name: "G",
                ty: "number",
                doc: "Green, from 0 to 1.",
            },
            Field {
                name: "B",
                ty: "number",
                doc: "Blue, from 0 to 1.",
            },
        ],
        operators: &[],
        methods: &[
            Function {
                name: "Lerp",
                doc: "The color `alpha` of the way from this one to `goal` (0 is this one, 1 is `goal`).",
                params: &[("goal", "Color"), ("alpha", "number")],
                returns: "Color",
            },
            Function {
                name: "ToHSV",
                doc: "Hue, saturation and value, each from 0 to 1, as `Color.fromHSV` takes them.",
                params: &[],
                returns: "(number, number, number)",
            },
            Function {
                name: "ToHex",
                doc: "Six lowercase hex digits without a `#`, such as `\"ff8000\"`.",
                params: &[],
                returns: "string",
            },
        ],
    },
    ValueType {
        class: "Transform",
        doc: "A position and a rotation together. `part.Transform` reads and writes the part's Position and Orientation; a Transform isn't saved.",
        fields: &[
            Field {
                name: "Position",
                ty: "Vector3",
                doc: "Where it is.",
            },
            Field {
                name: "X",
                ty: "number",
                doc: "The position's X.",
            },
            Field {
                name: "Y",
                ty: "number",
                doc: "The position's Y.",
            },
            Field {
                name: "Z",
                ty: "number",
                doc: "The position's Z.",
            },
            Field {
                name: "Rotation",
                ty: "Transform",
                doc: "The same turn at the origin.",
            },
            Field {
                name: "LookVector",
                ty: "Vector3",
                doc: "The way its front faces (its -Z), one unit long.",
            },
            Field {
                name: "RightVector",
                ty: "Vector3",
                doc: "Its right side (its +X), one unit long.",
            },
            Field {
                name: "UpVector",
                ty: "Vector3",
                doc: "Its top (its +Y), one unit long.",
            },
        ],
        operators: &[
            "__mul(self, other: Transform): Transform",
            "__mul(self, other: Vector3): Vector3",
            "__add(self, other: Vector3): Transform",
            "__sub(self, other: Vector3): Transform",
        ],
        methods: &[
            Function {
                name: "Inverse",
                doc: "The Transform that undoes this one: `cf * cf:Inverse()` is `Transform.identity`.",
                params: &[],
                returns: "Transform",
            },
            Function {
                name: "Lerp",
                doc: "The Transform `alpha` of the way to `goal`: the position in a straight line, and the rotation the short way round.",
                params: &[("goal", "Transform"), ("alpha", "number")],
                returns: "Transform",
            },
            Function {
                name: "ToWorldSpace",
                doc: "`other`, given relative to this Transform, in world space (`cf * other`).",
                params: &[("other", "Transform")],
                returns: "Transform",
            },
            Function {
                name: "ToObjectSpace",
                doc: "`other`, given in world space, relative to this Transform (`cf:Inverse() * other`).",
                params: &[("other", "Transform")],
                returns: "Transform",
            },
            Function {
                name: "PointToWorldSpace",
                doc: "A point given relative to this Transform, in world space (`cf * point`).",
                params: &[("point", "Vector3")],
                returns: "Vector3",
            },
            Function {
                name: "PointToObjectSpace",
                doc: "A point given in world space, relative to this Transform.",
                params: &[("point", "Vector3")],
                returns: "Vector3",
            },
            Function {
                name: "VectorToWorldSpace",
                doc: "A direction given relative to this Transform, turned into world space (the position doesn't count).",
                params: &[("direction", "Vector3")],
                returns: "Vector3",
            },
            Function {
                name: "VectorToObjectSpace",
                doc: "A direction given in world space, turned into this Transform's space (the position doesn't count).",
                params: &[("direction", "Vector3")],
                returns: "Vector3",
            },
            Function {
                name: "ToEulerAnglesYXZ",
                doc: "The angles around X, Y and Z in radians that `Transform.fromEulerAnglesYXZ` takes: an `Orientation`, in radians.",
                params: &[],
                returns: "(number, number, number)",
            },
        ],
    },
    ValueType {
        class: "Random",
        doc: "A random number generator from `Random.new(seed)`. The same seed gives the same numbers on every run and platform.",
        fields: &[],
        operators: &[],
        methods: &[
            Function {
                name: "NextNumber",
                doc: "A number from `min` (left out: 0) up to `max` (left out: 1).",
                params: &[("min?", "number"), ("max?", "number")],
                returns: "number",
            },
            Function {
                name: "NextInteger",
                doc: "A whole number from `min` to `max`, both included.",
                params: &[("min", "number"), ("max", "number")],
                returns: "number",
            },
            Function {
                name: "NextUnitVector",
                doc: "A direction one unit long, every direction equally likely.",
                params: &[],
                returns: "Vector3",
            },
            Function {
                name: "Shuffle",
                doc: "Puts the items of a list in a random order, in place.",
                params: &[("list", "{ any }")],
                returns: "()",
            },
            Function {
                name: "Clone",
                doc: "A new generator that gives the same numbers this one would from here.",
                params: &[],
                returns: "Random",
            },
        ],
    },
    ValueType {
        class: "NumberSequence",
        doc: "A number that changes over time from 0 to 1, such as a particle's size over its life: keypoints in time order, with straight lines between them.",
        fields: &[Field {
            name: "Keypoints",
            ty: "{ NumberSequenceKeypoint }",
            doc: "Its keypoints, the first at time 0 and the last at 1.",
        }],
        operators: &[],
        methods: &[],
    },
    ValueType {
        class: "NumberSequenceKeypoint",
        doc: "One point of a NumberSequence.",
        fields: &[
            Field {
                name: "Time",
                ty: "number",
                doc: "When, from 0 to 1.",
            },
            Field {
                name: "Value",
                ty: "number",
                doc: "The number then.",
            },
            Field {
                name: "Envelope",
                ty: "number",
                doc: "Give or take: each particle picks once where in this range it is.",
            },
        ],
        operators: &[],
        methods: &[],
    },
    ValueType {
        class: "ColorSequence",
        doc: "A color that changes over time from 0 to 1, such as a particle's color over its life.",
        fields: &[Field {
            name: "Keypoints",
            ty: "{ ColorSequenceKeypoint }",
            doc: "Its keypoints, the first at time 0 and the last at 1.",
        }],
        operators: &[],
        methods: &[],
    },
    ValueType {
        class: "ColorSequenceKeypoint",
        doc: "One point of a ColorSequence.",
        fields: &[
            Field {
                name: "Time",
                ty: "number",
                doc: "When, from 0 to 1.",
            },
            Field {
                name: "Value",
                ty: "Color",
                doc: "The color then.",
            },
        ],
        operators: &[],
        methods: &[],
    },
    ValueType {
        class: "PhysicalProperties",
        doc: "How a part weighs, grips and bounces. Where two parts touch, each coefficient is the average of theirs, weighted by their weights.",
        fields: &[
            Field {
                name: "Density",
                ty: "number",
                doc: "Mass per cubic unit, from 0.0001 to 100. Plastic is 1, Metal 7.85.",
            },
            Field {
                name: "Friction",
                ty: "number",
                doc: "From 0 (slides like ice) to 2 (grips).",
            },
            Field {
                name: "Elasticity",
                ty: "number",
                doc: "How much of its speed a bounce keeps, from 0 (none) to 1 (all).",
            },
            Field {
                name: "FrictionWeight",
                ty: "number",
                doc: "How much its friction counts against the other part's, from 0 to 100.",
            },
            Field {
                name: "ElasticityWeight",
                ty: "number",
                doc: "How much its elasticity counts against the other part's, from 0 to 100.",
            },
        ],
        operators: &[],
        methods: &[],
    },
    ValueType {
        class: "Span",
        doc: "One UI axis as a scale and pixel offset.",
        fields: &[
            Field {
                name: "Scale",
                ty: "number",
                doc: "The fraction of the parent size.",
            },
            Field {
                name: "Offset",
                ty: "number",
                doc: "The pixel offset.",
            },
        ],
        operators: &[],
        methods: &[],
    },
    ValueType {
        class: "Span2",
        doc: "A UI position or size with scale and pixel-offset components.",
        fields: &[
            Field {
                name: "X",
                ty: "Span",
                doc: "The horizontal component.",
            },
            Field {
                name: "Y",
                ty: "Span",
                doc: "The vertical component.",
            },
        ],
        operators: &[
            "__add(self, other: Span2): Span2",
            "__sub(self, other: Span2): Span2",
        ],
        methods: &[],
    },
    ValueType {
        class: "EnumItem",
        doc: "One choice of an enum, such as `Enum.Material.Neon`.",
        fields: &[
            Field {
                name: "Name",
                ty: "string",
                doc: "The item's name, such as `\"Neon\"`.",
            },
            Field {
                name: "Value",
                ty: "number",
                doc: "The item's number: an `Enum.RenderPriority`'s priority (`Enum.RenderPriority.Camera.Value` is 200), and for other enums its place in the list, from 0.",
            },
        ],
        operators: &[],
        methods: &[],
    },
    ValueType {
        class: "InputService",
        doc: "The player's keyboard, mouse, touch screen and game controllers, and the input map's actions, from `game:GetService(\"InputService\")`. ClientScripts only.",
        fields: &[
            Field {
                name: "InputBegan",
                ty: "Signal",
                doc: "Fires when a key, mouse button, controller button or finger goes down. The handler gets an InputObject and `gameProcessedEvent`, true when the game's UI took it (a click on a button, typing in a TextInput, a key that moved focus): `function(input, gameProcessedEvent) ... end`.",
            },
            Field {
                name: "InputChanged",
                ty: "Signal",
                doc: "Fires when the mouse moves, the wheel turns, a finger moves or a controller's stick moves, with the same arguments as InputBegan. `input.Delta` is how far it moved; for the wheel, `input.Position.Z` is the notches.",
            },
            Field {
                name: "InputEnded",
                ty: "Signal",
                doc: "Fires when a key, button or finger comes back up, with the same arguments as InputBegan.",
            },
            Field {
                name: "TouchStarted",
                ty: "Signal",
                doc: "Fires when a finger touches the screen, with the same arguments as InputBegan (before InputBegan).",
            },
            Field {
                name: "TouchMoved",
                ty: "Signal",
                doc: "Fires when a finger moves on the screen, with the same arguments as InputBegan.",
            },
            Field {
                name: "TouchEnded",
                ty: "Signal",
                doc: "Fires when a finger leaves the screen, with the same arguments as InputBegan.",
            },
            Field {
                name: "GamepadConnected",
                ty: "Signal",
                doc: "Fires when a controller is plugged in (or first used). The handler gets which one: `function(gamepad) ... end`, such as `Enum.UserInputType.Gamepad1`.",
            },
            Field {
                name: "GamepadDisconnected",
                ty: "Signal",
                doc: "Fires when a controller is unplugged, with which one, as GamepadConnected.",
            },
            Field {
                name: "MouseBehavior",
                ty: "EnumMouseBehavior",
                doc: "What the cursor does: `Default` moves freely; `LockCenter` holds it, hidden, in the middle of the window, and `LockCurrentPosition` where it is. While it's held, `GetMouseDelta` still says how far the mouse moved, for a camera.",
            },
            Field {
                name: "MouseIconEnabled",
                ty: "boolean",
                doc: "False hides the cursor over the game.",
            },
            Field {
                name: "TouchEnabled",
                ty: "boolean",
                doc: "Read only. True on a phone or tablet, and on a computer once its touch screen is used (or with the player's `--touch`): the engine's touch controls are on screen (unless `GuiService.TouchControlsEnabled` is false).",
            },
            Field {
                name: "KeyboardEnabled",
                ty: "boolean",
                doc: "Read only. False on a phone or tablet, which has no keyboard unless one is typed on.",
            },
            Field {
                name: "MouseEnabled",
                ty: "boolean",
                doc: "Read only. False on a phone or tablet, which has no mouse.",
            },
        ],
        operators: &[],
        methods: &[
            Function {
                name: "IsKeyDown",
                doc: "True while keyboard key `key` is held down, such as `Enum.KeyCode.W`.",
                params: &[("key", "EnumKeyCode")],
                returns: "boolean",
            },
            Function {
                name: "IsMouseButtonPressed",
                doc: "True while mouse button `button` is held, such as `Enum.UserInputType.MouseButton1`.",
                params: &[("button", "EnumUserInputType")],
                returns: "boolean",
            },
            Function {
                name: "GetMouseLocation",
                doc: "Where the mouse is, in pixels from the window's top left.",
                params: &[],
                returns: "Vector2",
            },
            Function {
                name: "GetMouseDelta",
                doc: "How far the mouse moved this frame, in pixels, right and down positive. It works while the cursor is locked (`MouseBehavior`).",
                params: &[],
                returns: "Vector2",
            },
            Function {
                name: "GetConnectedGamepads",
                doc: "The controllers plugged in, such as `{Enum.UserInputType.Gamepad1}`.",
                params: &[],
                returns: "{EnumUserInputType}",
            },
            Function {
                name: "IsGamepadButtonDown",
                doc: "True while controller `gamepad` holds `button`, such as `Enum.KeyCode.ButtonA`.",
                params: &[("gamepad", "EnumUserInputType"), ("button", "EnumKeyCode")],
                returns: "boolean",
            },
            Function {
                name: "GetGamepadState",
                doc: "An InputObject for each of controller `gamepad`'s buttons and sticks: `UserInputState` Begin while held, and the sticks' `Position`.",
                params: &[("gamepad", "EnumUserInputType")],
                returns: "{InputObject}",
            },
            Function {
                name: "IsActionPressed",
                doc: "True while something bound to action `name` in the input map is held, such as `\"Jump\"`. Input the UI took doesn't count.",
                params: &[("name", "string")],
                returns: "boolean",
            },
            Function {
                name: "GetActionAxis",
                doc: "Where axis action `name` points, such as `\"Move\"`: right and up positive, at most 1 long for keys and sticks (the mouse adds its pixels on top).",
                params: &[("name", "string")],
                returns: "Vector2",
            },
            Function {
                name: "GetActionInputs",
                doc: "The names of what action `name` is bound to now, such as `{\"Space\", \"ButtonA\"}`, for a controls menu.",
                params: &[("name", "string")],
                returns: "{string}",
            },
            Function {
                name: "RebindAction",
                doc: "Binds action `name` to `inputs` instead: `Enum.KeyCode` items, mouse buttons (`Enum.UserInputType.MouseButton1`) or an axis's name such as `\"W,A,S,D\"`. The built-in controllers use it at once. It's kept as the SaveService setting `Input/<name>`, so it's saved in slots and comes back when one loads.",
                params: &[("name", "string"), ("inputs", "{any}")],
                returns: "()",
            },
        ],
    },
    ValueType {
        class: "ActionService",
        doc: "Functions bound to inputs, from `game:GetService(\"ActionService\")`. When a bound input goes down, changes or comes up, only the highest-priority action bound to it is called (the latest bound, of equal ones), so a menu can take a key from the game until it's unbound. Input the UI took doesn't reach actions. ClientScripts only.",
        fields: &[],
        operators: &[],
        methods: &[
            Function {
                name: "BindAction",
                doc: "Calls `handler(actionName, inputState, inputObject)` for `inputs` (`Enum.KeyCode` or `Enum.UserInputType` items), at the default priority (2000). Binding a name again replaces it. With `createTouchButton` true, players on a touch screen also get a button for it among the touch controls (labeled with its name, or `SetTitle`'s text), which calls the handler with a Touch InputObject, Begin and End; players can move and size it like the rest.",
                params: &[
                    ("name", "string"),
                    ("handler", "(string, EnumUserInputState, InputObject) -> ()"),
                    ("createTouchButton", "boolean"),
                    ("...", "EnumItem"),
                ],
                returns: "()",
            },
            Function {
                name: "BindActionAtPriority",
                doc: "BindAction at `priority`: a higher number hides the same inputs from lower ones.",
                params: &[
                    ("name", "string"),
                    ("handler", "(string, EnumUserInputState, InputObject) -> ()"),
                    ("createTouchButton", "boolean"),
                    ("priority", "number"),
                    ("...", "EnumItem"),
                ],
                returns: "()",
            },
            Function {
                name: "SetTitle",
                doc: "The text on action `name`'s touch button (its name until set; nil goes back to it).",
                params: &[("name", "string"), ("title", "string?")],
                returns: "()",
            },
            Function {
                name: "UnbindAction",
                doc: "Unbinds action `name`, so the inputs go to the next action down.",
                params: &[("name", "string")],
                returns: "()",
            },
            Function {
                name: "UnbindAllActions",
                doc: "Unbinds every action.",
                params: &[],
                returns: "()",
            },
            Function {
                name: "GetBoundActionInfo",
                doc: "Action `name`'s `priorityLevel`, `inputTypes`, `createTouchButton` and `stackOrder`, or an empty table when it isn't bound.",
                params: &[("name", "string")],
                returns: "{[string]: any}",
            },
        ],
    },
    ValueType {
        class: "RunService",
        doc: "The game's frame loop, from `game:GetService(\"RunService\")`.",
        fields: &[
            Field {
                name: "Update",
                ty: "Signal",
                doc: "Fires once every frame, after physics. The handler gets the frame's length in seconds: `function(deltaTime) ... end`.",
            },
            Field {
                name: "BeforePhysics",
                ty: "Signal",
                doc: "Fires once every frame, before physics. The handler gets the game time and the frame's length, in seconds: `function(time, deltaTime) ... end`.",
            },
            Field {
                name: "BeforeRender",
                ty: "Signal",
                doc: "Fires once every frame just before it's drawn, after the functions bound with `BindToRenderStep`. The handler gets the frame's length in seconds. ClientScripts only.",
            },
        ],
        operators: &[],
        methods: &[
            Function {
                name: "BindToRenderStep",
                doc: "Runs `callback` with the frame's length every frame just before it's drawn, in `priority` order with the others bound (lowest first; `Enum.RenderPriority.Camera.Value` is 200). Binding a name again replaces it. ClientScripts only.",
                params: &[
                    ("name", "string"),
                    ("priority", "number"),
                    ("callback", "(number) -> ()"),
                ],
                returns: "()",
            },
            Function {
                name: "UnbindFromRenderStep",
                doc: "Stops what was bound as `name`. ClientScripts only.",
                params: &[("name", "string")],
                returns: "()",
            },
            Function {
                name: "IsServer",
                doc: "Whether this is a Script, on the server.",
                params: &[],
                returns: "boolean",
            },
            Function {
                name: "IsClient",
                doc: "Whether this is a ClientScript, on the player's side.",
                params: &[],
                returns: "boolean",
            },
            Function {
                name: "IsEditor",
                doc: "Whether the game runs in the editor (Play, or the Console), not the player.",
                params: &[],
                returns: "boolean",
            },
            Function {
                name: "IsRunning",
                doc: "Whether the game runs: false only in the editor's Console outside Play.",
                params: &[],
                returns: "boolean",
            },
        ],
    },
    ValueType {
        class: "Cleanup",
        doc: "Destroys Instances later without waiting, from `game:GetService(\"Cleanup\")`.",
        fields: &[],
        operators: &[],
        methods: &[Function {
            name: "AddItem",
            doc: "Destroys `instance` once `seconds` (left out: 10) have passed. Nothing happens if it's destroyed before then. The script carries on at once.",
            params: &[("instance", "Instance"), ("seconds?", "number")],
            returns: "()",
        }],
    },
    ValueType {
        class: "HttpService",
        doc: "JSON and GUIDs, from `game:GetService(\"HttpService\")`, on both sides; and in Scripts on a dedicated server, HTTP requests to the hosts the game's allowlist names (`multiplayer.http_allow` in `axcenity.json`, or Settings > This project > Multiplayer and Steam). A host's name never reaches a private address (this computer, the local network); list a server on your own network by its IP address. Requests take at most 10 seconds, send at most 1 MB and get back at most 4 MB, 16 at once and 500 a minute; redirects aren't followed. Each pauses the script until it's answered, and each is kept in the server's Shield evidence (without the URL's query).",
        fields: &[],
        operators: &[],
        methods: &[
            Function {
                name: "JSONEncode",
                doc: "`value` as JSON text. A table with keys 1, 2, 3 (or none) becomes an array; one with text keys an object. Numbers, strings, booleans and nil can go in; anything else, or a table inside itself, is an error.",
                params: &[("value", "any")],
                returns: "string",
            },
            Function {
                name: "JSONDecode",
                doc: "The value JSON text holds: arrays and objects become tables, `null` nil. Text that isn't JSON is an error saying the line and column of the mistake.",
                params: &[("json", "string")],
                returns: "any",
            },
            Function {
                name: "GenerateGUID",
                doc: "A new random ID such as `\"{0F8FAD5B-D9CB-469F-A165-70867728950E}\"`; `false` leaves the braces off.",
                params: &[("wrapInCurlyBraces?", "boolean")],
                returns: "string",
            },
            Function {
                name: "Request",
                doc: "Sends an HTTP request (Scripts on a dedicated server only): `Url`, `Method` (GET, HEAD, POST, PUT, PATCH or DELETE; GET if left out), `Headers` (a table of names and values) and `Body` (text). Returns `Success` (a 2xx status), `StatusCode`, `StatusMessage`, `Headers` (names in lower case) and `Body`; a status that isn't 2xx is an answer, not an error. A request the allowlist or a cap refuses, or that fails, is an error.",
                params: &[(
                    "options",
                    "{ Url: string, Method: string?, Headers: { [string]: string }?, Body: string? }",
                )],
                returns: "{ Success: boolean, StatusCode: number, StatusMessage: string, Headers: { [string]: string }, Body: string }",
            },
            Function {
                name: "Get",
                doc: "The body of a GET request to `url` (Scripts on a dedicated server only); a status that isn't 2xx is an error.",
                params: &[("url", "string"), ("headers", "{ [string]: string }?")],
                returns: "string",
            },
            Function {
                name: "Post",
                doc: "POSTs `body` (text: `JSONEncode` a table first) to `url` with `contentType` (`application/json` unless given) and returns the answer's body (Scripts on a dedicated server only); a status that isn't 2xx is an error.",
                params: &[
                    ("url", "string"),
                    ("body", "string"),
                    ("contentType", "string?"),
                    ("headers", "{ [string]: string }?"),
                ],
                returns: "string",
            },
        ],
    },
    ValueType {
        class: "PhysicsService",
        doc: "Collision groups, from `game:GetService(\"PhysicsService\")`. Changes last until Stop; the Collision Groups window (Shape tab) sets the ones a game starts with.",
        fields: &[],
        operators: &[],
        methods: &[
            Function {
                name: "RegisterCollisionGroup",
                doc: "Adds a collision group (at most 32, Default included). It collides with every group until set not to. Registering one that's there does nothing.",
                params: &[("name", "string")],
                returns: "()",
            },
            Function {
                name: "CollisionGroupSetCollidable",
                doc: "Sets whether parts in the two groups collide (and touch). Both must be registered.",
                params: &[
                    ("group1", "string"),
                    ("group2", "string"),
                    ("collidable", "boolean"),
                ],
                returns: "()",
            },
            Function {
                name: "CollisionGroupsAreCollidable",
                doc: "True if parts in the two groups collide. Both must be registered.",
                params: &[("group1", "string"), ("group2", "string")],
                returns: "boolean",
            },
        ],
    },
    ValueType {
        class: "RaycastParams",
        doc: "Which parts `world:Raycast`, `Spherecast`, `Blockcast` and `Shapecast` find, from `RaycastParams.new()`.",
        fields: &[
            Field {
                name: "FilterDescendantsInstances",
                ty: "{Instance}",
                doc: "These Instances and everything inside them are passed by (Exclude) or the only parts found (Include). Empty at first.",
            },
            Field {
                name: "FilterType",
                ty: "EnumRaycastFilterType",
                doc: "`Enum.RaycastFilterType.Exclude` (the default) or `Include`.",
            },
            Field {
                name: "CollisionGroup",
                ty: "string",
                doc: "Only parts in groups that collide with this one are found. `\"Default\"` at first.",
            },
            Field {
                name: "RespectCanCollide",
                ty: "boolean",
                doc: "If true, parts with `CanCollide` off are passed by. False at first.",
            },
            Field {
                name: "IgnoreWater",
                ty: "boolean",
                doc: "Kept for familiarity; there's no water yet, so it changes nothing.",
            },
            Field {
                name: "CompensateFor",
                ty: "Player?",
                doc: "Lag compensation: on a server, `world:Raycast` for this Player's shot tests moving parts where that Player saw them when they fired (their round trip plus the smoothing delay, at most 1 second back); their own character is tested where it is. nil at first.",
            },
        ],
        operators: &[],
        methods: &[Function {
            name: "AddToFilter",
            doc: "Adds an Instance, or a list of them, to `FilterDescendantsInstances`.",
            params: &[("instances", "Instance | {Instance}")],
            returns: "()",
        }],
    },
    ValueType {
        class: "OverlapParams",
        doc: "Which parts `world:GetPartBoundsInBox`, `GetPartBoundsInRadius` and `GetPartsInPart` list, from `OverlapParams.new()`.",
        fields: &[
            Field {
                name: "FilterDescendantsInstances",
                ty: "{Instance}",
                doc: "These Instances and everything inside them are passed by (Exclude) or the only parts listed (Include). Empty at first.",
            },
            Field {
                name: "FilterType",
                ty: "EnumRaycastFilterType",
                doc: "`Enum.RaycastFilterType.Exclude` (the default) or `Include`.",
            },
            Field {
                name: "CollisionGroup",
                ty: "string",
                doc: "Only parts in groups that collide with this one are listed. `\"Default\"` at first.",
            },
            Field {
                name: "RespectCanCollide",
                ty: "boolean",
                doc: "If true, parts with `CanCollide` off are passed by. False at first.",
            },
            Field {
                name: "MaxParts",
                ty: "number",
                doc: "The most parts listed; 0 (the default) lists them all.",
            },
        ],
        operators: &[],
        methods: &[Function {
            name: "AddToFilter",
            doc: "Adds an Instance, or a list of them, to `FilterDescendantsInstances`.",
            params: &[("instances", "Instance | {Instance}")],
            returns: "()",
        }],
    },
    ValueType {
        class: "ContentProvider",
        doc: "Loads files ahead of time, so they don't load the moment they're first needed, from `game:GetService(\"ContentProvider\")`. Both sides have it.",
        fields: &[Field {
            name: "RequestQueueSize",
            ty: "number",
            doc: "How many files are still waiting or loading in the background. Read-only.",
        }],
        operators: &[],
        methods: &[Function {
            name: "PreloadAsync",
            doc: "Pauses the script until everything in the list has loaded or failed; the game and other scripts go on meanwhile. An entry is a file path in the project (such as `\"assets/models/chair.glb\"`) or an Instance, which stands for the files it and its descendants use. A file that can't be loaded isn't an error here: why goes to the Output, and `callback`, if given, is called for each file with its path and `Enum.AssetFetchStatus.Success` or `Failure`.",
            params: &[
                ("contentIds", "{ string | Instance }"),
                ("callback", "((string, EnumAssetFetchStatus) -> ())?"),
            ],
            returns: "()",
        }],
    },
    ValueType {
        class: "DataService",
        doc: "The project's data tables (`assets/data/*.data.json`, made in the Data Table tab), from `game:GetService(\"DataService\")`. Scripts read them; they can't change them.",
        fields: &[],
        operators: &[],
        methods: &[
            Function {
                name: "GetTable",
                doc: "The table named `name`: `\"weapons\"` is `assets/data/weapons.data.json`. A table that isn't there, or can't be read, is an error saying why.",
                params: &[("name", "string")],
                returns: "DataTable",
            },
            Function {
                name: "CreateAbility",
                doc: "A new Ability (with no Parent) made from the row `key` of the table `name`, named `key`: each column named after an Ability property (Cooldown, CostAttribute, CostAmount, ActivationKey, BlockedByTags, Requires, GrantsTags, Duration, Icon) sets it, and the other columns become its attributes.",
                params: &[("name", "string"), ("key", "string")],
                returns: "Ability",
            },
            Function {
                name: "CreateEffect",
                doc: "A new Effect (with no Parent) made from the row `key` of the table `name`, named `key`: each column named after an Effect property (Attribute, Operation, Amount, Duration, Period, MaxStacks, GrantsTags) sets it, and the other columns become its attributes.",
                params: &[("name", "string"), ("key", "string")],
                returns: "Effect",
            },
        ],
    },
    ValueType {
        class: "HubService",
        doc: "A game's servers talking to each other, from `game:GetService(\"HubService\")` (Scripts only): messages on topics, and presence, values every server sees (such as which server a player is on). It goes through the game's hub: a server's rooms share their server's own, and servers on other computers share one when one runs it (`axcenity-server --hub`) and the others join it (`--hub-join`), all with the same `--hub-secret`. Sending never waits; what other servers send arrives at the start of a frame. Data is anything `HttpService:JSONEncode` takes, at most 64 KB; a server may publish about 100 messages a second.",
        fields: &[
            Field {
                name: "PresenceChanged",
                ty: "Signal",
                doc: "Fires when a presence key is set, changed or goes (data nil): `function(key, data) ... end`. A key goes when it's removed, its time runs out or the server that set it stops. When the hub can't be reached every key this server knew goes; they come back when it's reached again.",
            },
            Field {
                name: "ServerName",
                ty: "string",
                doc: "This server's name to the others, such as `\"eu-1/room-3\"` (`--hub-name`, then the room).",
            },
            Field {
                name: "IsConnected",
                ty: "boolean",
                doc: "Whether the hub can be reached now. While it can't, published messages are lost; subscriptions and this server's presence are sent again when it can.",
            },
        ],
        operators: &[],
        methods: &[
            Function {
                name: "Publish",
                doc: "Sends `data` to every server subscribed to `topic`, this one included. Nothing waits for it, and a server that isn't on the hub just then doesn't get it: keep what must last in `DatabaseService`.",
                params: &[("topic", "string"), ("data", "any")],
                returns: "()",
            },
            Function {
                name: "Subscribe",
                doc: "Calls `handler` with each message on `topic`: `function(data, info) ... end`, `info` having `From` (the sender's ServerName) and `Sent` (seconds since 1970). Returns a Connection; `Disconnect` it to stop.",
                params: &[
                    ("topic", "string"),
                    ("handler", "(any, { From: string, Sent: number }) -> ()"),
                ],
                returns: "Connection",
            },
            Function {
                name: "SetPresence",
                doc: "Sets the presence `key` to `data` for every server, for `seconds` (until removed or this server stops, if left out). Setting it again changes it and renews the time.",
                params: &[("key", "string"), ("data", "any"), ("seconds", "number?")],
                returns: "()",
            },
            Function {
                name: "RemovePresence",
                doc: "Takes the presence `key` away for every server.",
                params: &[("key", "string")],
                returns: "()",
            },
            Function {
                name: "GetPresence",
                doc: "The presence `key`'s data, or nil, and a table with `Server` (who set it) and `Expires` (seconds since 1970, or nil). Read from this server's copy, so it never waits.",
                params: &[("key", "string")],
                returns: "(any, { Server: string, Expires: number? }?)",
            },
            Function {
                name: "GetAllPresence",
                doc: "Every presence key this server knows, with its data.",
                params: &[],
                returns: "{ [string]: any }",
            },
            Function {
                name: "GetSortedMap",
                doc: "The hub's sorted map named `name`, shared by every server of the game: keys with values that stay for a while (at most 30 days), read back in sort key order. For what changes fast and needn't last, such as a server list or a live leaderboard; what must last goes in `DatabaseService`.",
                params: &[("name", "string")],
                returns: "SortedMap",
            },
            Function {
                name: "GetQueue",
                doc: "The hub's queue named `name`, shared by every server of the game, such as players waiting for a match. A `Read` hides what it took from other readers for `hiddenSeconds` (30 unless given, at most 3600); remove it with the read ID once it's handled, or it comes back.",
                params: &[("name", "string"), ("hiddenSeconds", "number?")],
                returns: "Queue",
            },
        ],
    },
    ValueType {
        class: "SortedMap",
        doc: "Keys and values in the hub's memory, from `HubService:GetSortedMap`, that every server of the game shares. Each item stays for the seconds it was written with (at most 30 days) and has an optional sort key, a number or text: items are read back with no sort key first, then numbers, then text, and by key among equals. A value is anything `HttpService:JSONEncode` takes, at most 64 KB. Each call pauses the script until the hub answers (an error after 10 seconds, or at once if the hub can't be reached).",
        fields: &[],
        operators: &[],
        methods: &[
            Function {
                name: "Get",
                doc: "The key's value and sort key, or nil.",
                params: &[("key", "string")],
                returns: "(any, (number | string)?)",
            },
            Function {
                name: "Set",
                doc: "Writes the key's value for `seconds`, whatever another server wrote meanwhile, with `sortKey` (none if left out). To change a value from what it is, use `Update`.",
                params: &[
                    ("key", "string"),
                    ("value", "any"),
                    ("seconds", "number"),
                    ("sortKey", "(number | string)?"),
                ],
                returns: "()",
            },
            Function {
                name: "Update",
                doc: "Calls `change` with the key's value and sort key (nil if none) and writes what it returns for `seconds`; if another server wrote in between, reads and calls again, so no update is lost. Returning nil leaves it as it is. Returns the new value and sort key.",
                params: &[
                    ("key", "string"),
                    (
                        "change",
                        "(any, (number | string)?) -> (any, (number | string)?)",
                    ),
                    ("seconds", "number"),
                ],
                returns: "(any, (number | string)?)",
            },
            Function {
                name: "Remove",
                doc: "Takes the key away; whether it was there.",
                params: &[("key", "string")],
                returns: "boolean",
            },
            Function {
                name: "GetRange",
                doc: "Up to `count` items (at most 200) in order, `\"Ascending\"` or `\"Descending\"`, as tables with `Key`, `Value` and `SortKey`. For the next page, pass the last item of this one as `after`.",
                params: &[
                    ("direction", "string"),
                    ("count", "number"),
                    ("after", "{ Key: string, SortKey: (number | string)? }?"),
                ],
                returns: "{ { Key: string, Value: any, SortKey: (number | string)? } }",
            },
        ],
    },
    ValueType {
        class: "Queue",
        doc: "Items in the hub's memory handed out in order (higher priority first, then oldest), from `HubService:GetQueue`, that every server of the game shares. A read hides its items from other readers for the queue's hidden time; `Remove` them with the read ID once handled, or they come back. Each item stays for the seconds it was added with (at most 30 days). Each call pauses the script until the hub answers.",
        fields: &[],
        operators: &[],
        methods: &[
            Function {
                name: "Add",
                doc: "Adds `value` (anything `HttpService:JSONEncode` takes, at most 64 KB) for `seconds`, with `priority` (0 unless given; higher goes first).",
                params: &[
                    ("value", "any"),
                    ("seconds", "number"),
                    ("priority", "number?"),
                ],
                returns: "()",
            },
            Function {
                name: "Read",
                doc: "Takes up to `count` items (at most 100) that aren't hidden, and hides them; returns their values and the read ID, or an empty table and nil. With `waitSeconds`, waits up to that long for an item when there's none.",
                params: &[("count", "number"), ("waitSeconds", "number?")],
                returns: "({ any }, string?)",
            },
            Function {
                name: "Remove",
                doc: "Removes the items the read `readId` took, if it still holds them (its hidden time isn't over); how many.",
                params: &[("readId", "string")],
                returns: "number",
            },
        ],
    },
    ValueType {
        class: "DatabaseService",
        doc: "A game's lasting data, shared by every server of the game, from `game:GetService(\"DatabaseService\")` (Scripts only). It is kept in a database file (`store.sqlite3` in the game's save folder, or the server's `--store` file), so it outlives a server and servers on one computer share it. Each call pauses the script until the database answers; the game goes on meanwhile.",
        fields: &[],
        operators: &[],
        methods: &[
            Function {
                name: "GetStore",
                doc: "The store named `name`: keys and values (tables, text, numbers and booleans), each key versioned. Such as `GetStore(\"Profiles\")`.",
                params: &[("name", "string")],
                returns: "Store",
            },
            Function {
                name: "GetRanking",
                doc: "The ranking named `name`: a number for each key, read back in order, for leaderboards.",
                params: &[("name", "string")],
                returns: "Ranking",
            },
        ],
    },
    ValueType {
        class: "TravelService",
        doc: "Sends players to another room of a multi-room server or to another server, from `game:GetService(\"TravelService\")` in a Script (a ClientScript gets an error: a device never moves itself; on a server with rooms, a device that asks to change room by itself is refused unless the server runs with `--players-change-rooms`). Moves are made at the end of the frame; one that can't be made fires `MoveFailed` and the player stays. Data for another server goes through `DatabaseService`, which a game's servers share: save it under the player's UserId before `SendToServer`, and read it in `PlayerAdded` there.",
        fields: &[Field {
            name: "MoveFailed",
            ty: "Signal",
            doc: "Fires when a move a Script asked for can't be made: `function(player, reason) ... end`, such as `\"The server is full.\"`, `\"That room isn't open.\"` or that this server has no rooms. The player stays where they are.",
        }],
        operators: &[],
        methods: &[
            Function {
                name: "MoveToRoom",
                doc: "Moves `player` to another room of this multi-room server on the same connection: the room with the ID `room`, `\"new\"` for a new one, or any room with a seat (nil or `\"any\"`). `data` (anything `HttpService:JSONEncode` takes, at most 64 KB as JSON) goes with them to that room's `GetArrivalData`; it never passes through their device, so it can be trusted.",
                params: &[("player", "Player"), ("room", "string?"), ("data", "any?")],
                returns: "()",
            },
            Function {
                name: "SendToServer",
                doc: "Sends `player` to another server by its join link (`axcenity://join/host:port#fingerprint`, or `host:port`): their device leaves and joins there with a token of its own, so that server checks the game as usual.",
                params: &[("player", "Player"), ("link", "string")],
                returns: "()",
            },
            Function {
                name: "GetArrivalData",
                doc: "What the room `player` was moved from gave `MoveToRoom` as data, or nil (they joined, or came without data). It's there when `Players.PlayerAdded` fires.",
                params: &[("player", "Player")],
                returns: "any",
            },
        ],
    },
    ValueType {
        class: "Store",
        doc: "Keys and values that last, from `DatabaseService:GetStore`. A key is text (or a whole number such as a UserId, used as text). A value is a table, text, number or boolean (as JSON: no Instances, functions or Vector3s), at most 4 MB. Every change gives the key a new version, and the last 10 values are kept.",
        fields: &[],
        operators: &[],
        methods: &[
            Function {
                name: "Get",
                doc: "The key's value, or nil, and a table with its `Version` and `Updated` (seconds since 1970). A value that can't be read (damaged) is an error saying so, never nil.",
                params: &[("key", "string | number")],
                returns: "(any, { Version: number, Updated: number }?)",
            },
            Function {
                name: "Set",
                doc: "Replaces the key's value, whatever another server wrote meanwhile; its new version. To change a value from what it is, use `Update`.",
                params: &[("key", "string | number"), ("value", "any")],
                returns: "number",
            },
            Function {
                name: "Update",
                doc: "Calls `change` with the key's value (or nil) and its info, and writes what it returns; if another server wrote in between, reads and calls again, so no update is lost. Returning nil leaves the value as it is. Returns the new value and version. Updates of one key on one server take turns.",
                params: &[
                    ("key", "string | number"),
                    (
                        "change",
                        "(any, { Version: number, Updated: number }?) -> any",
                    ),
                ],
                returns: "(any, number?)",
            },
            Function {
                name: "Increment",
                doc: "Adds `by` (1 unless given) to the number under the key (none counts as 0) in one step that no other server can split, and returns the new number. A key holding something else is an error.",
                params: &[("key", "string | number"), ("by", "number?")],
                returns: "number",
            },
            Function {
                name: "Remove",
                doc: "Takes the key's value away and returns what it was (nil if none). The removal is kept among its versions.",
                params: &[("key", "string | number")],
                returns: "any",
            },
            Function {
                name: "GetVersions",
                doc: "The key's last values, newest first (at most `count`, 10 unless given): tables with `Value`, `Version` and `Updated`. A removal is a version with a nil `Value`.",
                params: &[("key", "string | number"), ("count", "number?")],
                returns: "{ { Value: any, Version: number, Updated: number } }",
            },
            Function {
                name: "Lock",
                doc: "Holds the key for this server for `seconds` (60 unless given), such as a player's session, so another server's `Lock` says it's taken. Asking again renews it. Returns true, or false and who holds it. A crashed server's lock runs out by itself.",
                params: &[("key", "string | number"), ("seconds", "number?")],
                returns: "(boolean, string?)",
            },
            Function {
                name: "Unlock",
                doc: "Lets go of the key if this server holds it; whether it did.",
                params: &[("key", "string | number")],
                returns: "boolean",
            },
        ],
    },
    ValueType {
        class: "Ranking",
        doc: "A number for each key, read back in order, from `DatabaseService:GetRanking`: leaderboards and high scores.",
        fields: &[],
        operators: &[],
        methods: &[
            Function {
                name: "Set",
                doc: "Sets the key's number (a finite number).",
                params: &[("key", "string | number"), ("score", "number")],
                returns: "boolean",
            },
            Function {
                name: "Get",
                doc: "The key's number, or nil if it isn't in the ranking.",
                params: &[("key", "string | number")],
                returns: "number?",
            },
            Function {
                name: "Remove",
                doc: "Takes the key out of the ranking; whether it was in it.",
                params: &[("key", "string | number")],
                returns: "boolean",
            },
            Function {
                name: "GetTop",
                doc: "The first `count` entries (at most 100), highest first, after skipping `skip`; lowest first when `ascending` is true. Ties go by key. Each is a table with `Key` and `Score`: `for rank, entry in wins:GetTop(10) do`.",
                params: &[
                    ("count", "number"),
                    ("skip", "number?"),
                    ("ascending", "boolean?"),
                ],
                returns: "{ { Key: string, Score: number } }",
            },
        ],
    },
    ValueType {
        class: "DialogueService",
        doc: "Dialogues (`assets/dialogue/*.dialogue.json`, made in the Dialogue tab), from `game:GetService(\"DialogueService\")`. One runs at a time, for the local player: the dialogue box shows its lines and choices, and the character stands still. An InteractPrompt with a `Dialogue` starts one with no script. Both sides share it.",
        fields: &[Field {
            name: "Active",
            ty: "boolean",
            doc: "True while a dialogue runs.",
        }],
        operators: &[],
        methods: &[
            Function {
                name: "Start",
                doc: "Runs the dialogue at the project path `dialogue`, said by `speaker` (a Model; its Name is the speaker's when a Line has none), waits until it ends, and returns the name of the End it reached (`\"\"` for none). An error if another dialogue is running or this one can't run.",
                params: &[("dialogue", "string"), ("speaker", "Instance?")],
                returns: "string",
            },
            Function {
                name: "Advance",
                doc: "Goes on from the line shown, as the player pressing Interact does; with choices showing, picks the highlighted one.",
                params: &[],
                returns: "()",
            },
            Function {
                name: "Choose",
                doc: "Picks the choice shown `index` (from 1). An error with no choices showing.",
                params: &[("index", "number")],
                returns: "()",
            },
            Function {
                name: "Stop",
                doc: "Ends the running dialogue at once; Start returns `\"\"`.",
                params: &[],
                returns: "()",
            },
            Function {
                name: "GetLine",
                doc: "What the dialogue box shows, in the player's language: `{ Speaker, Text, Choices, Selected }`, or nil with no dialogue running.",
                params: &[],
                returns: "{ Speaker: string, Text: string, Choices: { string }, Selected: number }?",
            },
        ],
    },
    ValueType {
        class: "QuestService",
        doc: "Quests, from `game:GetService(\"QuestService\")`: rows of the data table `quests` (Title, Description), with objectives from `quest_objectives` (Quest, Kind: Count, Reach or Talk, Target, Count, Text). Their state is the player's data, so save slots keep it. The quest tracker shows the active ones. Both sides share it.",
        fields: &[
            Field {
                name: "QuestStarted",
                ty: "Signal",
                doc: "Fires with the quest's key when it starts: `function(quest) ... end`.",
            },
            Field {
                name: "QuestProgressed",
                ty: "Signal",
                doc: "Fires as an objective moves on: `function(quest, objective, progress) ... end`.",
            },
            Field {
                name: "QuestCompleted",
                ty: "Signal",
                doc: "Fires with the quest's key when it completes: `function(quest) ... end`.",
            },
        ],
        operators: &[],
        methods: &[
            Function {
                name: "Start",
                doc: "Starts the quest `quest` (its key in `quests`). Returns false when it's active or done already.",
                params: &[("quest", "string")],
                returns: "boolean",
            },
            Function {
                name: "Progress",
                doc: "Adds `amount` (1 if left out) to every active quest's Count objectives whose Target is `target`, up to their Count. A quest whose objectives are all done completes.",
                params: &[("target", "string"), ("amount", "number?")],
                returns: "()",
            },
            Function {
                name: "Complete",
                doc: "Completes the quest, whatever its objectives say. Returns false when it was done already.",
                params: &[("quest", "string")],
                returns: "boolean",
            },
            Function {
                name: "GetState",
                doc: "`\"NotStarted\"`, `\"Active\"` or `\"Completed\"`.",
                params: &[("quest", "string")],
                returns: "string",
            },
            Function {
                name: "GetActive",
                doc: "The keys of the active quests.",
                params: &[],
                returns: "{ string }",
            },
            Function {
                name: "GetObjectives",
                doc: "The quest's objectives in order, each `{ Key, Kind, Target, Text, Count, Progress, Done }` (Text in the player's language).",
                params: &[("quest", "string")],
                returns: "{ { Key: string, Kind: string, Target: string, Text: string, Count: number, Progress: number, Done: boolean } }",
            },
            Function {
                name: "GetTitle",
                doc: "The quest's Title, in the player's language.",
                params: &[("quest", "string")],
                returns: "string",
            },
        ],
    },
    ValueType {
        class: "GameplayService",
        doc: "The gameplay framework's shared calls (feature expansion AE-01.1), from `game:GetService(\"GameplayService\")`. Both sides have it; a ClientScript reads what its device has.",
        fields: &[],
        operators: &[],
        methods: &[
            Function {
                name: "Check",
                doc: "Tests a condition and returns `true`, or `false` and why not (\"its Mana is 10, below 20\"). The condition is JSON text or a table: `all`, `any` and `not` combine; `{tag = \"Status\"}` holds when the model has that tag or one under it; `{attribute = \"Mana\", atLeast = 20}` compares an attribute (`atLeast`, `atMost` or `equals`; a missing number counts as 0); `{faction = \"Bandits\"}` holds when the model is in that faction; `{relation = \"Hostile\"}` when its faction regards the other's (or `toward`'s) that way; `of = \"other\"` reads `other` instead of `subject`. A bad condition is an error naming the bad part.",
                params: &[
                    ("condition", "string | {[string]: any}"),
                    ("subject", "Instance"),
                    ("other", "Instance?"),
                ],
                returns: "(boolean, string?)",
            },
            Function {
                name: "FindById",
                doc: "The Instance in the game whose `GameplayId` attribute is `id`, or nil: a name for it that stays the same between runs and saves, for game data to point at (a shop's keeper, a quest's chest). Finding one again is quick. IDs should be unique; with two, which one is found isn't fixed.",
                params: &[("id", "string")],
                returns: "Instance?",
            },
        ],
    },
    ValueType {
        class: "FactionService",
        doc: "Factions and how they regard each other (feature expansion AE-01.1), from `game:GetService(\"FactionService\")`. The project's `factions` data table has a row per faction and a column per other faction, each `Friendly`, `Neutral` or `Hostile`; a missing cell is Neutral and a faction is Friendly to itself. A model's faction is its `Faction` attribute, else its Player's Team's `Faction`. Both sides have it.",
        fields: &[],
        operators: &[],
        methods: &[
            Function {
                name: "GetFaction",
                doc: "The faction `instance` is in: its `Faction` attribute, else its Player's Team's `Faction`. nil for none.",
                params: &[("instance", "Instance")],
                returns: "string?",
            },
            Function {
                name: "GetRelation",
                doc: "How faction `a` regards faction `b`: `\"Friendly\"`, `\"Neutral\"` or `\"Hostile\"`. Each is a faction's name or an Instance (its faction); nil when an Instance is in no faction. A change made with SetRelation wins over the table.",
                params: &[("a", "string | Instance"), ("b", "string | Instance")],
                returns: "string?",
            },
            Function {
                name: "SetRelation",
                doc: "Scripts only. From now on, faction `a` regards `b` as `relation` (`\"Friendly\"`, `\"Neutral\"` or `\"Hostile\"`); `b`'s view of `a` doesn't change. Players' devices see it too.",
                params: &[
                    ("a", "string | Instance"),
                    ("b", "string | Instance"),
                    ("relation", "string"),
                ],
                returns: "()",
            },
        ],
    },
    ValueType {
        class: "ItemService",
        doc: "Items as records (feature expansion AE-01.2), from `game:GetService(\"ItemService\")`. An item is a row of an `items` data table, named `\"table:key\"` (MaxStack, Weight, Category, Durability); ItemContainers hold its records. Scripts change them, each change all or nothing, returning `true` or `false` and why; both sides read them.",
        fields: &[
            Field {
                name: "Changed",
                ty: "Signal",
                doc: "Fires on both sides after a container's items change, on a player's device when the server's change arrives: `function(container) ... end`.",
            },
            Field {
                name: "RequestRefused",
                ty: "Signal",
                doc: "Fires on the server when it turns down a player's request (`RequestMove`, `RequestSplit`, `RequestSwap`): `function(player, why) ... end`.",
            },
        ],
        operators: &[],
        methods: &[
            Function {
                name: "Give",
                doc: "Gives `count` (1) of `item` to the container, topping up its stacks first, with the record's own `attributes` (booleans, numbers, strings). Refused when it's full, too heavy or doesn't take the item's category. Scripts only.",
                params: &[
                    ("container", "Instance"),
                    ("item", "string"),
                    ("count", "number?"),
                    ("attributes", "{[string]: any}?"),
                ],
                returns: "(boolean, string?)",
            },
            Function {
                name: "Take",
                doc: "Takes `count` of an item (`\"table:key\"`, 1 by default, from the last stacks first) or of one record (its `Id`; all of it by default). Scripts only.",
                params: &[
                    ("container", "Instance"),
                    ("item", "string | number"),
                    ("count", "number?"),
                ],
                returns: "(boolean, string?)",
            },
            Function {
                name: "Move",
                doc: "Moves `count` of the record `id` (all of it by default) to another container (or the same), stacking where it can; a whole record that doesn't stack keeps its `Id`. Scripts only.",
                params: &[
                    ("from", "Instance"),
                    ("to", "Instance"),
                    ("id", "number"),
                    ("count", "number?"),
                ],
                returns: "(boolean, string?)",
            },
            Function {
                name: "MoveAll",
                doc: "Moves every record to another container, all or nothing. Scripts only.",
                params: &[("from", "Instance"), ("to", "Instance")],
                returns: "(boolean, string?)",
            },
            Function {
                name: "Split",
                doc: "Splits `count` off a stack into a new record beside it, returning its `Id`, or nil and why. Scripts only.",
                params: &[
                    ("container", "Instance"),
                    ("id", "number"),
                    ("count", "number"),
                ],
                returns: "(number?, string?)",
            },
            Function {
                name: "Swap",
                doc: "Swaps the records in two slots (from 1). Scripts only.",
                params: &[("container", "Instance"), ("a", "number"), ("b", "number")],
                returns: "(boolean, string?)",
            },
            Function {
                name: "SetDurability",
                doc: "Sets a record's durability (nil: none). Scripts only.",
                params: &[
                    ("container", "Instance"),
                    ("id", "number"),
                    ("durability", "number?"),
                ],
                returns: "(boolean, string?)",
            },
            Function {
                name: "SetItemAttribute",
                doc: "Sets one of a record's own values (a boolean, number or string; nil removes it). Scripts only.",
                params: &[
                    ("container", "Instance"),
                    ("id", "number"),
                    ("name", "string"),
                    ("value", "any"),
                ],
                returns: "(boolean, string?)",
            },
            Function {
                name: "GetItems",
                doc: "The container's records in slot order, each `{Id, Item, Count, Durability, Attributes}`.",
                params: &[("container", "Instance")],
                returns: "{{Id: number, Item: string, Count: number, Durability: number?, Attributes: {[string]: any}}}",
            },
            Function {
                name: "GetItem",
                doc: "The record `id`, with its `Container`, or nil.",
                params: &[("id", "number")],
                returns: "{Id: number, Item: string, Count: number, Durability: number?, Attributes: {[string]: any}, Container: Instance}?",
            },
            Function {
                name: "Count",
                doc: "How many of `item` the container holds, in every stack.",
                params: &[("container", "Instance"), ("item", "string")],
                returns: "number",
            },
            Function {
                name: "Weight",
                doc: "What the container's items weigh together.",
                params: &[("container", "Instance")],
                returns: "number",
            },
            Function {
                name: "Drop",
                doc: "Drops `count` (all) of the record `id` into the world at `position` (with none: a little ahead of the character of the Player the container is in), as a world item: a Model in the Workspace with a part, a `Pickup` InteractPrompt and a Public ItemContainer named `WorldItem` holding the record. Returns the Model, or nil and why. The record moves, so nothing is made or lost. Scripts only.",
                params: &[
                    ("container", "Instance"),
                    ("id", "number"),
                    ("count", "number?"),
                    ("position", "Vector3?"),
                ],
                returns: "(Instance?, string?)",
            },
            Function {
                name: "Pickup",
                doc: "Moves everything in the world item (its Model) into the container, all or nothing; the Model goes once it's empty. A player picks one up with its `Pickup` prompt, into the first ItemContainer directly in their Player that takes it. Scripts only.",
                params: &[("worldItem", "Instance"), ("container", "Instance")],
                returns: "(boolean, string?)",
            },
            Function {
                name: "OpenFor",
                doc: "Opens the container for the player: its records reach their device and they may use it with requests from anywhere, as their own, until `CloseFor` or it's destroyed (a shop, a bank, a trade). Not for a container in ServerStorage or ServerScriptService. Scripts only.",
                params: &[("player", "Instance"), ("container", "Instance")],
                returns: "()",
            },
            Function {
                name: "CloseFor",
                doc: "Closes a container `OpenFor` opened for the player; returns whether it was open. Their device's copy empties. Scripts only.",
                params: &[("player", "Instance"), ("container", "Instance")],
                returns: "boolean",
            },
            Function {
                name: "Equip",
                doc: "Equips one of the record `id` from `from` into the equipment container's slot its `EquipSlot` names, moving what's in that slot to `from`. The item's `Requires` must hold for the equipment's holder (the Model it's in, or its Player's character). While equipped, its `Stat.<name>` columns add to the holder's stats, and an item with a Tool template (a Tool whose `Item` names it, in ReplicatedStorage or ServerStorage) is in the holder's hand. Scripts only.",
                params: &[
                    ("from", "Instance"),
                    ("equipment", "Instance"),
                    ("id", "number"),
                ],
                returns: "(boolean, string?)",
            },
            Function {
                name: "Unequip",
                doc: "Moves the item in the equipment's `slot` to the container `to`, all or nothing. Scripts only.",
                params: &[
                    ("equipment", "Instance"),
                    ("slot", "string"),
                    ("to", "Instance"),
                ],
                returns: "(boolean, string?)",
            },
            Function {
                name: "GetEquipped",
                doc: "The record in the equipment's `slot`, as `GetItems` gives each, or nil.",
                params: &[("equipment", "Instance"), ("slot", "string")],
                returns: "{Id: number, Item: string, Count: number, Durability: number?, Attributes: {[string]: any}}?",
            },
            Function {
                name: "RequestEquip",
                doc: "From a ClientScript: asks the server to `Equip` the record `id` from `from` into the equipment, both containers the local player may use. `RequestMove` can't put items into equipment; this is how a player does. Returns whether it asked.",
                params: &[
                    ("from", "Instance"),
                    ("equipment", "Instance"),
                    ("id", "number"),
                ],
                returns: "boolean",
            },
            Function {
                name: "RequestUnequip",
                doc: "From a ClientScript: asks the server to `Unequip` the equipment's `slot` into `to`, both containers the local player may use. Returns whether it asked.",
                params: &[
                    ("equipment", "Instance"),
                    ("slot", "string"),
                    ("to", "Instance"),
                ],
                returns: "boolean",
            },
            Function {
                name: "RequestMove",
                doc: "From a ClientScript: asks the server to move `count` (all) of the record `id` between two containers the local player may use (their own, under their Player or character, or a Public one within 12 studs of their character). The server checks again and runs `Move`; returns whether it asked. A refusal fires `RequestRefused` on the server.",
                params: &[
                    ("from", "Instance"),
                    ("to", "Instance"),
                    ("id", "number"),
                    ("count", "number?"),
                ],
                returns: "boolean",
            },
            Function {
                name: "RequestSplit",
                doc: "From a ClientScript: asks the server to split `count` off the record `id`, as `Split` does, in a container the local player may use. Returns whether it asked.",
                params: &[
                    ("container", "Instance"),
                    ("id", "number"),
                    ("count", "number"),
                ],
                returns: "boolean",
            },
            Function {
                name: "RequestDrop",
                doc: "From a ClientScript: asks the server to drop `count` (all) of the record `id` from a container the local player may use, a little ahead of their character. Returns whether it asked.",
                params: &[
                    ("container", "Instance"),
                    ("id", "number"),
                    ("count", "number?"),
                ],
                returns: "boolean",
            },
            Function {
                name: "RequestPickup",
                doc: "From a ClientScript: asks the server to pick up the world item (its Model) into the local player's own containers, as its `Pickup` prompt does. It must be within 12 studs of their character. Returns whether it asked.",
                params: &[("worldItem", "Instance")],
                returns: "boolean",
            },
            Function {
                name: "RequestSwap",
                doc: "From a ClientScript: asks the server to swap two slots (from 1), as `Swap` does, in a container the local player may use. Returns whether it asked.",
                params: &[("container", "Instance"), ("a", "number"), ("b", "number")],
                returns: "boolean",
            },
        ],
    },
    ValueType {
        class: "PathService",
        doc: "Paths across the game's navigation mesh, the one NavigationAgents and Humanoids' `MoveTo` walk on, from `game:GetService(\"PathService\")`: plan a patrol, check that a target can be reached, or move an NPC of your own. Both sides have it.",
        fields: &[],
        operators: &[],
        methods: &[
            Function {
                name: "CreatePath",
                doc: "A new Path, not computed yet. Call `path:Compute(from, to)` on it.",
                params: &[],
                returns: "Path",
            },
            Function {
                name: "IsReachable",
                doc: "True when a character standing at `from` could walk to `to`: both are on walkable ground joined by a route. Cheaper than computing a path.",
                params: &[("from", "Vector3"), ("to", "Vector3")],
                returns: "boolean",
            },
        ],
    },
    ValueType {
        class: "FirearmService",
        doc: "Firearm physics for scripts, from `game:GetService(\"FirearmService\")`: a shot's push (bullet and powder gas momentum), how the gun and hands move after it (slide cycle, muzzle flip, kick), the bullet's flight with drag and real gravity, and layered gunshots that are heard after the sound has traveled and dulled by the air. A gun's spec is `{ Cartridge = \"9x19mm\", Mass = 0.905, Barrel = 0.114, BoreHeight = 0.019, Action = \"ShortRecoil\", Hands = \"TwoHands\" }` in SI units (kg, m, N), with optional `SlideMass`, `BarrelMass`, `SpringPreload`, `SpringFull` (N, slide home and fully back), `Travel`, `UnlockTravel`, `Velocity` (m/s, else the cartridge's corrected for the barrel) and `GasSlideShare`; Action is `\"Fixed\"` (a revolver), `\"ShortRecoil\"`, `\"Blowback\"` or `\"Gas\"`; Hands `\"TwoHands\"` or `\"OneHand\"`. Both sides have it.",
        fields: &[],
        operators: &[],
        methods: &[
            Function {
                name: "GetCartridge",
                doc: "The load named `name` (`\"9x19mm\"`, `\".45 ACP\"`, `\".50 AE\"`, `\"5.7x28mm\"`, `\".357 Magnum\"`, `\".38 Special\"`, `\".380 ACP\"`, `\".40 S&W\"`, `\".44 Magnum\"`; any case): `{ Name, BulletMass, ChargeMass, Velocity, ReferenceBarrel, Diameter, BallisticCoefficient }` in kg, m/s and m, the coefficient G1 in lb/in². Typical factory figures.",
                params: &[("name", "string")],
                returns: "{ [string]: any }",
            },
            Function {
                name: "GetCartridges",
                doc: "The names of the loads the engine knows.",
                params: &[],
                returns: "{ string }",
            },
            Function {
                name: "Simulate",
                doc: "What one shot of the gun `spec` describes does: `MuzzleVelocity`, `MuzzleEnergy`, `Supersonic`, `Impulse` (N·s), `FreeRecoilVelocity`, `FreeRecoilEnergy`, `Flip` (the muzzle's highest rise, degrees) and `FlipTime`, `Dip` (below the start after the slide slams home), `Kick` (m back toward the shooter) and `KickTime`, `SettleTime` (back within half a degree), `UnlockTime`, `SlideBackTime`, `SlideHomeTime`, `SlideSpeed`, `PeakForce` (N on the hands) and the muzzle's `SpringFrequency` (Hz) and `SpringDamping`.",
                params: &[("spec", "{ [string]: any }")],
                returns: "{ [string]: any }",
            },
            Function {
                name: "CreateRecoil",
                doc: "A `Recoil` for the gun `spec` describes: call `Fire` at each shot and `Step` each frame, and add its offsets to the weapon and camera.",
                params: &[("spec", "{ [string]: any }")],
                returns: "Recoil",
            },
            Function {
                name: "Cast",
                doc: "Flies a bullet from `origin` toward `direction` (units) with drag and real gravity, ray-casting each 1/240 s of its flight with `workspace:Raycast` and `params`, and returns that hit with `Time` (s since the shot), `Speed` (m/s), `Energy` (J), `Velocity` (units/s) and `Traveled` (m), or nil if it hit nothing in 6 s. `load` is a cartridge's name (its velocity) or a gun's spec (its barrel's).",
                params: &[
                    ("origin", "Vector3"),
                    ("direction", "Vector3"),
                    ("load", "string | { [string]: any }"),
                    ("params", "RaycastParams?"),
                ],
                returns: "{ [string]: any }?",
            },
            Function {
                name: "PlayShot",
                doc: "Plays a gunshot at `position` from the Sounds in `folder`, by name: `shot_fp` or `FirstPerson` (the shooter's own, played alone when `own` is true, from `position` so it is heard on the gun), and `shot_near` / `Near`, `shot_mid` / `Mid` and `shot_far` / `Far` for everyone else, blended by how far the camera is (near to 15 m, mid from 40 m to 80 m, far past 160 m). A layer with several Sounds plays one at random, a little faster or slower and louder or softer each time. Each takes its Sound's Volume, PlaybackSpeed, roll-off distances and SoundGroup, and is heard after the time the sound takes to travel from there, dulled by the air on the way.",
                params: &[
                    ("folder", "Instance"),
                    ("position", "Vector3"),
                    ("own", "boolean?"),
                ],
                returns: "()",
            },
        ],
    },
    ValueType {
        class: "Recoil",
        doc: "A gun's recoil as it plays out, from `FirearmService:CreateRecoil(spec)`: the engine's simulation of one shot (the slide's cycle, the hands as damped springs), added up over every shot still moving the gun, so quick shots climb. Read the offsets after `Step` each frame and add them to the weapon (and the camera).",
        fields: &[
            Field {
                name: "Pitch",
                ty: "number",
                doc: "Muzzle up, degrees.",
            },
            Field {
                name: "Yaw",
                ty: "number",
                doc: "Muzzle sideways, degrees (a little random each shot).",
            },
            Field {
                name: "Roll",
                ty: "number",
                doc: "Roll, degrees (a little random each shot).",
            },
            Field {
                name: "Back",
                ty: "number",
                doc: "The gun's travel back toward the shooter, units.",
            },
            Field {
                name: "Up",
                ty: "number",
                doc: "The gun's rise, units.",
            },
            Field {
                name: "Slide",
                ty: "number",
                doc: "The slide's travel, 0 (home) to 1 (fully back), for the newest shot.",
            },
            Field {
                name: "CameraPitch",
                ty: "number",
                doc: "How much of the flip the camera takes, degrees.",
            },
            Field {
                name: "CameraYaw",
                ty: "number",
                doc: "How much of the sideways the camera takes, degrees.",
            },
            Field {
                name: "Moving",
                ty: "boolean",
                doc: "True while a shot still moves the gun.",
            },
            Field {
                name: "Flip",
                ty: "number",
                doc: "One shot's highest muzzle rise, degrees.",
            },
            Field {
                name: "Stats",
                ty: "{ [string]: any }",
                doc: "What `FirearmService:Simulate` says of the gun.",
            },
        ],
        operators: &[],
        methods: &[
            Function {
                name: "Fire",
                doc: "Starts a shot. `scale` (default 1) scales it, for a weaker load or a braced gun.",
                params: &[("scale", "number?")],
                returns: "()",
            },
            Function {
                name: "Step",
                doc: "Moves every shot on by `dt` seconds.",
                params: &[("dt", "number")],
                returns: "()",
            },
            Function {
                name: "Reset",
                doc: "Forgets every shot: the gun is still.",
                params: &[],
                returns: "()",
            },
        ],
    },
    ValueType {
        class: "Path",
        doc: "A walk across the navigation mesh, from `PathService:CreatePath()`. While a computed path is kept, every rebuild of the mesh checks it again, so `Blocked` fires when something moves across it. A path nothing holds is forgotten with its handlers; `Destroy` forgets one sooner.",
        fields: &[
            Field {
                name: "Status",
                ty: "string",
                doc: "`\"NotComputed\"` before `Compute`, `\"Success\"` when it found a walk, or `\"NoPath\"` when it didn't (`Reason` says why).",
            },
            Field {
                name: "Reason",
                ty: "string?",
                doc: "Why there's no path: `\"StartOffMesh\"` (the start isn't on walkable ground), `\"DestinationOffMesh\"`, or `\"NotConnected\"` (no walkable route joins them). nil when there's a path.",
            },
            Field {
                name: "Blocked",
                ty: "Signal",
                doc: "Fires when a rebuilt mesh cuts the computed path, with the number of the first waypoint that can't be reached any more (from 1): `function(index) ... end`. Compute again to go round. A mesh is rebuilt about 0.6 s after an anchored part moves.",
            },
            Field {
                name: "Unblocked",
                ty: "Signal",
                doc: "Fires when a rebuilt mesh opens a blocked path again.",
            },
        ],
        operators: &[],
        methods: &[
            Function {
                name: "Compute",
                doc: "Finds the walk from `from` to `to` on the mesh as it stands, at once (the first call builds the mesh), and returns `Status`. Each point is moved onto the ground under it.",
                params: &[("from", "Vector3"), ("to", "Vector3")],
                returns: "string",
            },
            Function {
                name: "GetWaypoints",
                doc: "The corners of the walk, from the start to the destination, both on the ground. A character can walk straight from each to the next. Empty without a path.",
                params: &[],
                returns: "{ Vector3 }",
            },
            Function {
                name: "Destroy",
                doc: "Forgets the path: it stops being checked, its handlers are dropped and `Status` goes back to `\"NotComputed\"`.",
                params: &[],
                returns: "()",
            },
        ],
    },
    ValueType {
        class: "ConsoleService",
        doc: "The game's own commands for the Game Console (F9), from `game:GetService(\"ConsoleService\")`. A ClientScript's commands run on that device, a Script's on the server.",
        fields: &[Field {
            name: "AllowedUserIds",
            ty: "{number}",
            doc: "On the server: the `UserId`s of the players who may run its commands from another device, such as `{123}`. The device that hosts, or plays offline, always may.",
        }],
        operators: &[],
        methods: &[Function {
            name: "RegisterCommand",
            doc: "Adds the command `name` (one word), with `help` for the console's `help` list. Typed as `name arg1 arg2`, it calls `callback(player, \"arg1\", \"arg2\")` in a task of its own; `player` is who typed it. Registering a name again replaces it.",
            params: &[
                ("name", "string"),
                ("help", "string"),
                ("callback", "(player: Player?, ...string) -> ()"),
            ],
            returns: "()",
        }],
    },
    ValueType {
        class: "DataTable",
        doc: "A data table, read-only. Each call reads the version in use now, so an edit made during Play is what the next call sees.",
        fields: &[],
        operators: &[],
        methods: &[
            Function {
                name: "Get",
                doc: "The row with this key, or nil if there's none.",
                params: &[("key", "string")],
                returns: "DataRow?",
            },
            Function {
                name: "GetAll",
                doc: "Every row, by its key: `for key, row in weapons:GetAll() do`. A new table each call.",
                params: &[],
                returns: "{ [string]: DataRow }",
            },
            Function {
                name: "Keys",
                doc: "Every row's key, in the table's order. A new list each call.",
                params: &[],
                returns: "{ string }",
            },
            Function {
                name: "Count",
                doc: "How many rows the table has.",
                params: &[],
                returns: "number",
            },
            Function {
                name: "GetRows",
                doc: "Every row in the table's order as a 1-indexed list. A new list each call.",
                params: &[],
                returns: "{ DataRow }",
            },
        ],
    },
    ValueType {
        class: "DataRow",
        doc: "One row of a data table, read by column name: `row.Damage`. Numbers, strings, booleans, Vector3s and Colors are what they say; an enum is its option's name, an asset its path, and a reference the row it names (nil for none). `for column, value in row do` goes through its columns. Changing it is an error: tables are read-only in scripts.",
        fields: &[],
        operators: &[],
        methods: &[],
    },
    ValueType {
        class: "LoadFirst",
        doc: "What loads first on the player's side, from `game:GetService(\"LoadFirst\")`.",
        fields: &[],
        operators: &[],
        methods: &[Function {
            name: "RemoveDefaultLoadingScreen",
            doc: "Says the game is ready: the loading screen goes once it has been up for its minimum time. Only waited for when the project's loading screen is set to wait for a script. ClientScripts only.",
            params: &[],
            returns: "()",
        }],
    },
    ValueType {
        class: "TweenService",
        doc: "Moves properties smoothly to goals over time, from `game:GetService(\"TweenService\")`.",
        fields: &[],
        operators: &[],
        methods: &[Function {
            name: "Create",
            doc: "A Tween that moves each property in `goals` (a table such as `{Position = Vector3.new(0, 5, 0)}`) of `instance` from where it is to its goal, as `tweenInfo` says. Numbers, Vector3s, Colors, Span2s and booleans (which switch at the end) can be tweened. Call `Play` to start it.",
            params: &[
                ("instance", "Instance"),
                ("tweenInfo", "TweenInfo"),
                ("goals", "{ [string]: any }"),
            ],
            returns: "Tween",
        }],
    },
    ValueType {
        class: "TagService",
        doc: "Tags on Instances, from `game:GetService(\"TagService\")`. An Instance counts as tagged while it is in the game. Tags are saved with the world, in prefabs and in save slots, and copied by `Clone`; the editor's Tags panel lists them.",
        fields: &[],
        operators: &[],
        methods: &[
            Function {
                name: "AddTag",
                doc: "Gives `instance` the tag `tag`. Adding a tag it has does nothing.",
                params: &[("instance", "Instance"), ("tag", "string")],
                returns: "()",
            },
            Function {
                name: "RemoveTag",
                doc: "Takes the tag `tag` off `instance`.",
                params: &[("instance", "Instance"), ("tag", "string")],
                returns: "()",
            },
            Function {
                name: "HasTag",
                doc: "Whether `instance` has the tag `tag`.",
                params: &[("instance", "Instance"), ("tag", "string")],
                returns: "boolean",
            },
            Function {
                name: "HasTagUnder",
                doc: "Whether `instance` has the tag `prefix` or one under it: a dot makes the hierarchy, so `\"Status\"` matches `Status.Stunned` (not `StatusBar`).",
                params: &[("instance", "Instance"), ("prefix", "string")],
                returns: "boolean",
            },
            Function {
                name: "GetTags",
                doc: "The tags of `instance`, in the order they were added.",
                params: &[("instance", "Instance")],
                returns: "{string}",
            },
            Function {
                name: "GetTagged",
                doc: "Every Instance in the game with the tag `tag`, parents before their children.",
                params: &[("tag", "string")],
                returns: "{Instance}",
            },
            Function {
                name: "GetTaggedUnder",
                doc: "Every Instance in the game with the tag `prefix` or one under it (`\"Status\"` finds `Status.Stunned` and `Status.Frozen`), parents before their children.",
                params: &[("prefix", "string")],
                returns: "{Instance}",
            },
            Function {
                name: "GetAllTags",
                doc: "Every tag an Instance in the game has, sorted.",
                params: &[],
                returns: "{string}",
            },
            Function {
                name: "GetInstanceAddedSignal",
                doc: "An event that fires with an Instance when it gets the tag `tag` while in the game, or joins the game with it (such as a tagged clone put in the World).",
                params: &[("tag", "string")],
                returns: "Signal",
            },
            Function {
                name: "GetInstanceRemovedSignal",
                doc: "An event that fires with an Instance when it loses the tag `tag`, or leaves the game with it (taken out, or destroyed).",
                params: &[("tag", "string")],
                returns: "Signal",
            },
        ],
    },
    ValueType {
        class: "SaveService",
        doc: "Save slots, player data, settings and checkpoints, from `game:GetService(\"SaveService\")`. Slots are files in the player's data for this game, never in the project, so saving during Play doesn't change the project. Both sides share the same data.",
        fields: &[],
        operators: &[],
        methods: &[
            Function {
                name: "SaveSlot",
                doc: "Writes save slot `slot` (1 to 999): the player data, the world state (every part and model in the World, and Lighting; not scripts or Screens), the active checkpoint and the settings. Replaces what the slot held.",
                params: &[("slot", "number")],
                returns: "()",
            },
            Function {
                name: "LoadSlot",
                doc: "Puts the game back as slot `slot` was saved: player data, world state, the active checkpoint and settings. Parts and models still in the world keep being the same Instances. A slot that doesn't exist, or can't be read, is an error and changes nothing.",
                params: &[("slot", "number")],
                returns: "()",
            },
            Function {
                name: "HasSlot",
                doc: "True if slot `slot` has been saved.",
                params: &[("slot", "number")],
                returns: "boolean",
            },
            Function {
                name: "DeleteSlot",
                doc: "Deletes save slot `slot` if it exists. Returns true if a saved file was removed, false otherwise.",
                params: &[("slot", "number")],
                returns: "boolean",
            },
            Function {
                name: "SetPlayerData",
                doc: "Keeps `value` for the player under `name`, such as `SaveService:SetPlayerData(\"Coins\", 10)`: a boolean, number, string, Vector3, Vector2, Color, Span2 or EnumItem. nil removes it. Saved in slots and captured at checkpoints.",
                params: &[("name", "string"), ("value", "any")],
                returns: "()",
            },
            Function {
                name: "GetPlayerData",
                doc: "The player data kept under `name`, or nil.",
                params: &[("name", "string")],
                returns: "any",
            },
            Function {
                name: "SetSetting",
                doc: "Keeps a game setting under `name`, such as `SaveService:SetSetting(\"Volume\", 0.5)`, with the same values as SetPlayerData. Saved in slots, but not captured at checkpoints. The `UI/` names are the game UI settings (see GuiService), and `Audio/MasterVolume` is `UserGameSettings.MasterVolume`; `Look/MouseSensitivity`, `Look/GamepadLookSensitivity` and `Look/InvertLook` are UserGameSettings' look settings.",
                params: &[("name", "string"), ("value", "any")],
                returns: "()",
            },
            Function {
                name: "GetSetting",
                doc: "The setting kept under `name`, or nil.",
                params: &[("name", "string")],
                returns: "any",
            },
            Function {
                name: "SetCheckpoint",
                doc: "Makes `checkpoint` the active Checkpoint, and captures the player data and world state now, for RestoreCheckpoint.",
                params: &[("checkpoint", "Checkpoint")],
                returns: "()",
            },
            Function {
                name: "GetCheckpoint",
                doc: "The active Checkpoint, or nil.",
                params: &[],
                returns: "Checkpoint?",
            },
            Function {
                name: "RestoreCheckpoint",
                doc: "Puts back the player data and world state captured at the active checkpoint, and stands the player character (the one whose controller owns the camera) at its Position. An error if no checkpoint is active.",
                params: &[],
                returns: "()",
            },
        ],
    },
    ValueType {
        class: "LevelService",
        doc: "The game's levels, from `game:GetService(\"LevelService\")`: `world.json` is the start level, and each other level is `levels/<name>.world.json`. A level is its World; SharedStorage, Players, Lighting, PlayerSetup and Teams stay the same from level to level. Both sides share it.",
        fields: &[
            Field {
                name: "CurrentLevel",
                ty: "string",
                doc: "The name of the level in the World now: the start level until LoadLevel loads another (in the editor's Play, the open level).",
            },
            Field {
                name: "LevelLoaded",
                ty: "Signal",
                doc: "Fires with the level's name once LoadLevel (or LoadSlot, for a slot saved in another level) has put it in the World: `function(name) ... end`. Connect again to things in the new level here.",
            },
        ],
        operators: &[],
        methods: &[
            Function {
                name: "LoadLevel",
                doc: "Puts the level `name` in place of the World, such as `LevelService:LoadLevel(\"Castle\", \"Gate\")`. The World's Screens and the players' characters stay; everything else in it is replaced, and the levels added with AddLevel go. Characters stand on the Instance called `spawnName` in the new level, or on one of their SpawnPoints. The loading screen shows, and LevelLoaded fires once it's in.",
                params: &[("name", "string"), ("spawnName", "string?")],
                returns: "()",
            },
            Function {
                name: "AddLevel",
                doc: "Copies the level `name` into a new Model of that name in the World, beside the current level, and returns the Model. An error if it's added already.",
                params: &[("name", "string")],
                returns: "Model",
            },
            Function {
                name: "RemoveLevel",
                doc: "Takes the level `name`, added with AddLevel, out of the World. An error if it isn't added.",
                params: &[("name", "string")],
                returns: "()",
            },
        ],
    },
    ValueType {
        class: "NetworkService",
        doc: "Hosting and joining games, from `game:GetService(\"NetworkService\")`, so a menu can do them. Players who join appear in `Players` on every device (the worlds aren't shared yet). Both sides have it; in the editor's Play, Host and Join fail and FindLanGames finds nothing.",
        fields: &[
            Field {
                name: "IsHost",
                ty: "boolean",
                doc: "True while this device is hosting a multiplayer game. Read-only.",
            },
            Field {
                name: "IsConnected",
                ty: "boolean",
                doc: "True while this device is hosting or joined to a multiplayer game. Read-only.",
            },
            Field {
                name: "SteamRunning",
                ty: "boolean",
                doc: "True when the game runs on Steam: the project names a Steam App ID and Steam started. Then Host hosts on Steam, friends join from Steam (an invite or Join Game) and InviteFriends opens Steam's invite dialog. Read-only.",
            },
            Field {
                name: "ConnectionFailed",
                ty: "Signal",
                doc: "Fires with why when hosting or joining fails, a join is refused (such as a version mismatch, a wrong password or a full game) or the connection is lost: `function(reason) ... end`.",
            },
            Field {
                name: "JoinInfoChanged",
                ty: "Signal",
                doc: "Fires when what GetJoinInfo returns changed: hosting started or stopped, the router forwarded the port, or the relay gave a join code (these arrive a moment after Host).",
            },
        ],
        operators: &[],
        methods: &[
            Function {
                name: "Host",
                doc: "Hosts the game on this device on UDP `port` (47800 if left out), for at most `Players.MaxPlayers` players; with a `password`, only players who give it can join. ConnectionFailed fires if the port is taken.",
                params: &[("port", "number?"), ("password", "string?")],
                returns: "()",
            },
            Function {
                name: "Join",
                doc: "Joins the game hosted at `address`, such as `NetworkService:Join(\"192.168.1.20:47800\")`, with its `password` if it has one. Also takes a join link, a relay code, `steam:<SteamID64>` (a host on Steam) and `steam-lobby:<id>` (a Steam lobby, checked to be this game and version before joining its host). The player on this device may be renamed (a second `Player` is `Player2`). ConnectionFailed fires with why if it fails or is refused.",
                params: &[("address", "string"), ("password", "string?")],
                returns: "()",
            },
            Function {
                name: "FindLanGames",
                doc: "Asks the local network for hosts of this game, waits about a second (it pauses the script), and returns what answered: `{ Name, Version, Address, Players, MaxPlayers, HasPassword }` each, `Address` ready for Join.",
                params: &[],
                returns: "{ { Name: string, Version: string, Address: string, Players: number, MaxPlayers: number, HasPassword: boolean } }",
            },
            Function {
                name: "GetJoinInfo",
                doc: "While hosting, what other players join with, for a menu to show or copy: `Address` (this computer's network address and port, for players on the same network), `PublicAddress` (the address the router forwards to the game, once it has), `Link` (the join link of a secured game: through the relay when there's a code, else the public address, else the network address; on Steam, `steam-lobby:<id>` once its lobby is made, else `steam:<SteamID64>`) and `Code` (the relay's join code, such as \"K7Q-M2P\"). Each is nil when it doesn't apply, and all are while not hosting. Any of them goes to Join.",
                params: &[],
                returns: "{ Address: string?, PublicAddress: string?, Link: string?, Code: string? }",
            },
            Function {
                name: "Disconnect",
                doc: "Leaves the game joined, or stops hosting; the other players leave `Players`.",
                params: &[],
                returns: "()",
            },
            Function {
                name: "InviteFriends",
                doc: "On Steam (SteamRunning), opens Steam's overlay to invite friends to the game this device hosts or joined; a friend who accepts joins it, starting the game if it isn't running. Off Steam, or with no game, it does nothing and warns.",
                params: &[],
                returns: "()",
            },
        ],
    },
    ValueType {
        class: "ReplayService",
        doc: "Recording the game to a `.replay` file, and keeping the last few seconds for a kill cam, from `game:GetService(\"ReplayService\")`. Each device records its own world as replication shows it; nothing is simulated again, so a replay looks the same each time. Watch a file with `axcenity-player --replay <file> <game>`. Both sides have it.",
        fields: &[
            Field {
                name: "IsRecording",
                ty: "boolean",
                doc: "Read-only: true between StartRecording and StopRecording.",
            },
            Field {
                name: "BufferSeconds",
                ty: "number",
                doc: "Keeps the last this many seconds in memory (0, the default, keeps none; at most 60), for PlayBuffer.",
            },
        ],
        operators: &[],
        methods: &[
            Function {
                name: "StartRecording",
                doc: "Starts recording this device's game (again, if one was going).",
                params: &[],
                returns: "()",
            },
            Function {
                name: "StopRecording",
                doc: "Ends the recording and saves it as `<name>.replay` in the player's data folder, under `replays` (a server's beside its saves). `name` is 1 to 64 letters, digits, spaces, `-` or `_`.",
                params: &[("name", "string")],
                returns: "()",
            },
            Function {
                name: "PlayBuffer",
                doc: "Shows the last `BufferSeconds` on this device's screen, through `player`'s character's eyes if given (a kill cam), then goes back to the game; Escape ends it early. The game goes on underneath. Set BufferSeconds first.",
                params: &[("player", "Player?")],
                returns: "()",
            },
        ],
    },
    ValueType {
        class: "ShieldService",
        doc: "The game's side of Axcenity Shield, its multiplayer protection, from `game:GetService(\"ShieldService\")` in a Script (a ClientScript gets an error: a player's device is never trusted with it). Exceptions let a player do more for a while without being flagged; orders warn, restrict, kick or ban through the same safeguards as the game's enforcement ladder (a ban needs a proved identity, a ban for good needs sure evidence from two rules, the cap on actions a minute, a dry run), and each is kept as evidence, decided by `script`. Nothing here lowers protection: turning Shield off, changing evidence and lifting bans stay with the game's `shield.json` and the server's console. Calls are carried out at the end of the frame; a call Shield refuses (such as a restriction longer than a day) is a warning in the server's log.",
        fields: &[
            Field {
                name: "PlayerFlagged",
                ty: "Signal",
                doc: "Fires when the server caught what a player's device sent breaking a rule: `function(player, reason, rule) ... end`, `rule` being the Shield rule's name, such as `\"net.rate.remote\"`. `Players.PlayerFlagged` fires too, without the rule.",
            },
            Field {
                name: "ActionTaken",
                ty: "Signal",
                doc: "Fires when Shield warned, restricted, kicked or banned a player: `function(player, action, reason, decidedBy) ... end`, `action` being `\"warn\"`, `\"restrict\"`, `\"kick\"` or `\"ban\"` and `decidedBy` the ladder's step (such as `\"enforcement.steps[0]\"`) or `\"script\"`. Nothing fires in a dry run or past the cap.",
            },
        ],
        operators: &[],
        methods: &[
            Function {
                name: "AllowMovement",
                doc: "Lets `player`'s character do more than its controller's limits for `seconds` (a jetpack, a dash, a ghost power): `limits` is a table of `Speed` (units a second), `Fly` and `ThroughWalls`, such as `{ Speed = 40, Fly = true }`. Kept as evidence; it never counts against them. The host's own player is never checked, so it needs none.",
                params: &[
                    ("player", "Player"),
                    (
                        "limits",
                        "{ Speed: number?, Fly: boolean?, ThroughWalls: boolean? }",
                    ),
                    ("seconds", "number"),
                ],
                returns: "()",
            },
            Function {
                name: "ExpectTeleport",
                doc: "Lets `player`'s character go further than a teleport once within `seconds` (5 if left out, at most 60): call it when the game teleports them on their device.",
                params: &[("player", "Player"), ("seconds", "number?")],
                returns: "()",
            },
            Function {
                name: "AllowGain",
                doc: "Lets `player`'s balance in `currency` grow by `amount` beyond the policy's ledger rate within `seconds` (5 if left out): a purchase or a reward given at once. The currency must be one the game's `shield.json` ledger names.",
                params: &[
                    ("player", "Player"),
                    ("currency", "string"),
                    ("amount", "number"),
                    ("seconds", "number?"),
                ],
                returns: "()",
            },
            Function {
                name: "ValidateHit",
                doc: "Whether a hit `shooter` claims on `target` (a part) at `hitPosition` stands: judged against where the target was as the shooter's device showed it, and within `maxRange` of their character if given. It pauses the script until the end of the frame. A refused hit flags the shooter and is kept as evidence.",
                params: &[
                    ("shooter", "Player"),
                    ("target", "Instance"),
                    ("hitPosition", "Vector3"),
                    ("maxRange", "number?"),
                ],
                returns: "boolean",
            },
            Function {
                name: "Warn",
                doc: "Shows `message` (1 to 200 characters on one line) in `player`'s chat, as Shield.",
                params: &[("player", "Player"), ("message", "string")],
                returns: "()",
            },
            Function {
                name: "Restrict",
                doc: "Refuses what `player`'s device sends in `category`, `\"Movement\"` (their character is held where the server has it) or `\"Network\"` (their NetworkEvents and NetworkFunctions), for `seconds` (1 to 86400), for `reason`.",
                params: &[
                    ("player", "Player"),
                    ("category", "string"),
                    ("seconds", "number"),
                    ("reason", "string"),
                ],
                returns: "()",
            },
            Function {
                name: "Kick",
                doc: "Takes `player` out of the game, telling them `reason` (1 to 500 characters), and keeps it as evidence. Unlike `Player:Kick`, it counts toward the policy's cap on actions a minute.",
                params: &[("player", "Player"), ("reason", "string")],
                returns: "()",
            },
            Function {
                name: "Ban",
                doc: "Bans `player` for `days` (at most 3650), or for good if left out, for `reason`, and takes them out. A player nothing proved (no key or Steam) is kicked instead, and a ban for good needs High-confidence evidence from two rules in the flag window, or it's a kick too: the same safeguards as the policy's ladder. The ban is kept in the server's ban file; only its console lifts it.",
                params: &[
                    ("player", "Player"),
                    ("reason", "string"),
                    ("days", "number?"),
                ],
                returns: "()",
            },
            Function {
                name: "GetRiskScore",
                doc: "`player`'s risk score: their flags weighted by severity and confidence, fading by half every 5 minutes; 0 for none. As the server last shared it (each frame something new was recorded, else every second).",
                params: &[("player", "Player")],
                returns: "number",
            },
            Function {
                name: "GetEvidence",
                doc: "The newest security events about `player`, at most 20, newest first: `{ Rule, Category, Severity, Confidence, Reason, Outcome, Time }` each (`Time` in game seconds). A copy: changing it changes nothing Shield keeps.",
                params: &[("player", "Player")],
                returns: "{ { Rule: string, Category: string, Severity: string, Confidence: string, Reason: string, Outcome: string, Time: number } }",
            },
            Function {
                name: "IsRestricted",
                doc: "Whether `player` is restricted in `category` (`\"Movement\"` or `\"Network\"`) now.",
                params: &[("player", "Player"), ("category", "string")],
                returns: "boolean",
            },
        ],
    },
    ValueType {
        class: "LocalizationService",
        doc: "The language UI text shows, from `game:GetService(\"LocalizationService\")`. A Label or Button with a `TextKey` shows that key's value from the project's string table (`strings.json`, edited in the UI Designer's Strings tab) in `Language`, or its own Text when there's none. Both sides share it.",
        fields: &[
            Field {
                name: "Language",
                ty: "string",
                doc: "The active language, such as `\"English\"`: one of `Languages`, the first when the game starts. Setting it changes every bound label and button; a language the table doesn't have is an error and changes nothing.",
            },
            Field {
                name: "Languages",
                ty: "{ string }",
                doc: "The string table's languages, in order. Read only.",
            },
        ],
        operators: &[],
        methods: &[Function {
            name: "GetString",
            doc: "`key`'s value in the active language, or nil when the string table has none.",
            params: &[("key", "string")],
            returns: "string?",
        }],
    },
    ValueType {
        class: "GuiService",
        doc: "The player's game UI settings, from `game:GetService(\"GuiService\")`, for a settings menu. They change every HUD and menu (and the UI Designer's artboard) and never the 3D world, and they're separate from the editor's own appearance. Both sides share them, and save slots keep them (as the settings `UI/TextScale`, `UI/HighContrast`, `UI/ReducedMotion`, `UI/Captions` and `UI/CaptionSounds`).",
        fields: &[
            Field {
                name: "TextScale",
                ty: "number",
                doc: "How much bigger UI text is drawn than it's authored, from 0.5 to 3; 1 is as authored. Text with TextScaled on still fits its box. Anything else is an error and changes nothing.",
            },
            Field {
                name: "HighContrast",
                ty: "boolean",
                doc: "If true, UI text is drawn black or white (whichever is nearer its color) and see-through backgrounds are drawn solid.",
            },
            Field {
                name: "ReducedMotion",
                ty: "boolean",
                doc: "If true, UI motion that's only for looks happens at once: CSS transitions, tweens of UI elements, and the Animations and AnimationTracks playing on them jump to where they end (a looping one holds its first frame). Events such as Completed and Stopped still fire.",
            },
            Field {
                name: "Captions",
                ty: "boolean",
                doc: "True (the default) shows the words of speech and announcements this player hears at the bottom of the screen: a playing Sound's Caption (CaptionKind Speech) and the text of a line played with PlayLipSync and its Sound. At most two show at once, the nearest first, each long enough to read. False shows none.",
            },
            Field {
                name: "CaptionSounds",
                ty: "boolean",
                doc: "If true (false by default), sound effects' captions show too: a Sound's Caption with CaptionKind SoundEffect, such as \"[door creaks]\". Nothing shows while Captions is false.",
            },
            Field {
                name: "CutsceneIsPlaying",
                ty: "boolean",
                doc: "Read only. True while a Sequence with LockPlayerInput plays or is paused (a cutscene): the engine draws none of its overlays but the dialogue box (no InteractPrompts, hotbar, quest tracker, chat or leaderboard), so a game's own HUD can hide too, as the templates' GameMenu hides its menu button. Both sides.",
            },
            Field {
                name: "MenuIsOpen",
                ty: "boolean",
                doc: "Set by a game menu's ClientScript while it's open (the templates' GameMenu does): the cursor is free and shown, the character stands still, InteractPrompts, the hotbar, chat and leaderboard hide, and input reaches the game's scripts with gameProcessedEvent true. This device only; ClientScripts only.",
            },
            Field {
                name: "TouchControlsEnabled",
                ty: "boolean",
                doc: "True (the default) shows the engine's touch controls on a touch screen: a movement stick, Jump, Crouch, Run, Use while a prompt shows, and Fire, Aim and Drop while a Tool is in hand, with the rest of the screen turning the camera. Set it to false in a game that draws its own. A game changes the defaults in its `touch_controls.json`. ClientScripts only.",
            },
        ],
        operators: &[],
        methods: &[
            Function {
                name: "LeaveGame",
                doc: "Ends the game on this device, as a menu's Leave or Quit button does: the player closes (a joined player leaves the server), and the editor stops Play. ClientScripts only.",
                params: &[],
                returns: "()",
            },
            Function {
                name: "EditTouchControls",
                doc: "Opens the touch controls' edit mode, as the game menu's Controls page does on a touch screen: the player drags controls where they want them, pinches or sizes them, hides the ones they don't use and sets how see-through they are, then taps Done. What they choose is kept on their device for this game. ClientScripts only.",
                params: &[],
                returns: "()",
            },
        ],
    },
    ValueType {
        class: "XRService",
        doc: "A game played in a VR headset, from `game:GetService(\"XRService\")`. ClientScripts only: the headset is on the player's own head. `Enabled` says whether the game is in one now; the transforms are where the player's head and hands are in the world this frame; `Vibrate` buzzes a controller; `GetPinch` and `Pinched` are each hand's pinch, a bare hand's or a controller trigger's. The engine moves the player itself, by teleport or smoothly on the stick (or by pinching with bare hands), and turns them with the other stick (or a pinched swipe): `MoveMode` and `TurnMode` choose how, and `MovementEnabled = false` turns that off for a game that moves its player another way. The controllers are also the game's gamepad, so the input map's gamepad bindings and InputService read their sticks, triggers and buttons. Outside a headset the service is there all the same: `Enabled` is false, the transforms are nil and `Vibrate` does nothing, so one script serves both.",
        fields: &[
            Field {
                name: "Enabled",
                ty: "boolean",
                doc: "Read only. Whether the game is being played in a VR headset (the same as `UserGameSettings.XRActive`).",
            },
            Field {
                name: "MoveMode",
                ty: "EnumXRMoveMode",
                doc: "How the move stick moves the player: Teleport (point an arc at where to stand, turn the stick to choose the way to face, let go to be there) or Smooth (walk on the stick). It is the player's own setting, the same one as `UserGameSettings.XRMoveMode` and the game menu's VR page: a change holds at once and is kept on their computer, and nil goes back to Teleport.",
            },
            Field {
                name: "TurnMode",
                ty: "EnumXRTurnMode",
                doc: "How the turn stick turns the player: Snap (a fixed angle at a flick) or Smooth (round while it's held). The player's own setting, the same one as `UserGameSettings.XRTurnMode`; nil goes back to Snap.",
            },
            Field {
                name: "MovementEnabled",
                ty: "boolean",
                doc: "Whether the engine's own moving and turning in a headset is on. True as a game starts. Set it false to move the player yourself, or to hold them still for a moment: the sticks then do nothing by themselves (scripts still read them as the gamepad's), while walking about the real room still moves the character. It is the game's, not the player's, and isn't kept.",
            },
            Field {
                name: "Teleported",
                ty: "Signal",
                doc: "Fires when the built-in teleport has moved the player, with where their feet now are: `function(position: Vector3) ... end`.",
            },
            Field {
                name: "Pinched",
                ty: "Signal",
                doc: "Fires as a hand's pinch closes, with which hand: `function(hand: EnumXRHand) ... end`. A bare hand pinches when its thumb and index tips meet (1.5 cm), and opens again past 3 cm; a controller pinches when its trigger is pulled. A pinch clicking the screen UI doesn't fire it. The built-in moving and turning use pinches too, so a game that gives the pinch its own meaning sets `MovementEnabled = false`.",
            },
        ],
        operators: &[],
        methods: &[
            Function {
                name: "GetHeadTransform",
                doc: "Where the player's head is in the world this frame (the point between their eyes; -Z is the way they look), or nil outside a headset or while the headset has lost tracking.",
                params: &[],
                returns: "Transform?",
            },
            Function {
                name: "GetHandTransform",
                doc: "Where `hand` is in the world this frame: the grip of the controller it holds (in the closed hand, where a held thing sits), or its palm when the headset tracks the bare hand. Nil outside a headset or while that hand isn't tracked. `XRService:GetHandTransform(Enum.XRHand.Right)`.",
                params: &[("hand", "EnumXRHand")],
                returns: "Transform?",
            },
            Function {
                name: "GetAimTransform",
                doc: "Where `hand` points this frame: a Transform looking along its aim (-Z), for pointing at things and shooting. For a controller it is at the controller; for a bare hand it is the hand's ray, from the shoulder through the hand, the one it points at the screen UI with. Nil outside a headset and while that hand isn't tracked.",
                params: &[("hand", "EnumXRHand")],
                returns: "Transform?",
            },
            Function {
                name: "GetPinch",
                doc: "How closed `hand`'s pinch is this frame, from 0 (open) to 1 (pinched): a bare hand's thumb and index tips (1 when they touch), or how far the controller's trigger is pulled. 0 outside a headset and while that hand isn't tracked.",
                params: &[("hand", "EnumXRHand")],
                returns: "number",
            },
            Function {
                name: "Vibrate",
                doc: "Buzzes the controller in `hand`: `strength` from 0 to 1 (0.5 when left out) for `seconds` (0.1 when left out, 2 at most). Does nothing outside a headset.",
                params: &[
                    ("hand", "EnumXRHand"),
                    ("strength", "number?"),
                    ("seconds", "number?"),
                ],
                returns: "()",
            },
        ],
    },
    ValueType {
        class: "UserGameSettings",
        doc: "This computer's graphics settings, from `game:GetService(\"UserGameSettings\")`, for a settings menu. `GraphicsQuality` picks a preset, and each other field overrides one of its values; reading a field gives the value chosen (its override, or the preset's), and setting it to nil goes back to the preset's. Changing the preset keeps the overrides. Saved on this computer by the player (never in the game); in the editor's Play they start from the editor's Graphics settings and are put back at Stop. The GPU may draw less than was chosen: the player's log and the editor's Settings say why. ClientScripts only.",
        fields: &[
            Field {
                name: "GraphicsQuality",
                ty: "EnumGraphicsQuality",
                doc: "The preset: Low, Medium, High or Ultra, or Automatic (High, or Low on a computer without a graphics card).",
            },
            Field {
                name: "ShadowQuality",
                ty: "EnumShadowQuality",
                doc: "The sun's shadow map: Off, Low (1024² × 2 cascades), Medium (2048² × 2), High (2048² × 3) or Ultra (4096² × 4), and how many spot lights cast shadows (none up to Low, then 2, 4, 8) and point lights (none up to Low, then 1, 2, 4).",
            },
            Field {
                name: "ShadowDistance",
                ty: "number",
                doc: "The farthest shadows reach, in units: a ceiling on `Lighting.ShadowDistance`.",
            },
            Field {
                name: "PostProcessing",
                ty: "boolean",
                doc: "False turns bloom and tone mapping off, whatever Lighting asks for.",
            },
            Field {
                name: "RenderScale",
                ty: "number",
                doc: "The scene's size as a fraction of the window's, from 0.33 to 2 (kept within that; UpscalingMode names the usual ones). The UI is always drawn at the window's size.",
            },
            Field {
                name: "DynamicResolutionFrameRate",
                ty: "number?",
                doc: "Dynamic resolution: a frame rate (20 to 360) the render scale moves to hold, between 50% and 100% unless the player's settings say otherwise, while the GPU is what holds frames back. nil turns it off (the default). Needs a GPU that can time its frames.",
            },
            Field {
                name: "DynamicResolutionMinScale",
                ty: "number",
                doc: "The lowest render scale dynamic resolution may drop to, from 0.35 to 2 in steps of 0.05 (0.5 unless set). Can only be set while dynamic resolution is on (DynamicResolutionFrameRate isn't nil); nil goes back to 0.5. It's never above DynamicResolutionMaxScale.",
            },
            Field {
                name: "DynamicResolutionMaxScale",
                ty: "number",
                doc: "The highest render scale dynamic resolution may rise to, from 0.35 to 2 in steps of 0.05 (1 unless set). Can only be set while dynamic resolution is on (DynamicResolutionFrameRate isn't nil); nil goes back to 1.",
            },
            Field {
                name: "TextureQuality",
                ty: "EnumTextureQuality",
                doc: "How sharp surface textures are: Full, Half or Quarter of their width and height. Full also keeps them sharp where a surface is seen at a glancing angle (4× anisotropic filtering).",
            },
            Field {
                name: "TextureBudget",
                ty: "number",
                doc: "The most GPU memory textures may take, in megabytes (16 to 65536): over it, the least recently drawn surface textures lose their largest mips. Reads as the override or the preset's (256 at Low, 512 at Medium, 1024 at High, 2048 at Ultra); without an override a card with more memory may keep more. nil goes back to the preset's.",
            },
            Field {
                name: "AntiAliasing",
                ty: "EnumAntiAliasing",
                doc: "How edges are smoothed: Off, FXAA, MSAA2, MSAA4 or TAA (each frame drawn a fraction of a pixel aside and blended with the frames before, following what moves: smooths edges and thin shapes, a little soft). No preset picks TAA.",
            },
            Field {
                name: "AmbientOcclusion",
                ty: "EnumAmbientOcclusion",
                doc: "How corners and creases darken their ambient light: Off, Low or High.",
            },
            Field {
                name: "ReflectionQuality",
                ty: "EnumReflectionQuality",
                doc: "How the sky is reflected and lights surfaces: Low works its gradient out per pixel (no sky image), Medium, High and Ultra bake it into a 64², 128² or 256² cubemap.",
            },
            Field {
                name: "ContactShadows",
                ty: "boolean",
                doc: "Short shadows found on screen for the small gaps the shadow maps miss, such as under a part resting on the floor. On at High and Ultra.",
            },
            Field {
                name: "ShadowLOD",
                ty: "boolean",
                doc: "Whether the farthest shadow cascade draws each caster at the level of detail its size in that map calls for, not the camera's, which saves time with many trees. On at every preset.",
            },
            Field {
                name: "ScreenSpaceReflections",
                ty: "boolean",
                doc: "Whether smooth and wet surfaces reflect what's on the screen. On at High and Ultra.",
            },
            Field {
                name: "CameraReflectionProbe",
                ty: "boolean",
                doc: "Whether a reflection probe follows the camera, one face a frame, so a canopy or an eave darkens reflections where no ReflectionProbe's box is. Needs ReflectionQuality Medium or more. On at Ultra.",
            },
            Field {
                name: "WetReflections",
                ty: "boolean",
                doc: "Whether wet weather turns on ScreenSpaceReflections and CameraReflectionProbe while surfaces are wet, so puddles and wet roofs mirror what stands around them instead of a bare sky. On at Medium.",
            },
            Field {
                name: "RealtimeGI",
                ty: "boolean",
                doc: "Light probe volumes traced again a few probes each frame, so their bounced light follows a moving sun or changing lamps. Off at every preset, and off on a GPU without compute shaders.",
            },
            Field {
                name: "ScreenSpaceGI",
                ty: "boolean",
                doc: "Light bounced off what's on the screen near a surface, such as a red wall's glow on the floor beside it, gathered by ambient occlusion from the last frame's picture. Needs AmbientOcclusion. On at High and Ultra.",
            },
            Field {
                name: "VolumetricFog",
                ty: "boolean",
                doc: "An Atmosphere's fog lit by the sun with its shadows (sun shafts) and by lamps. On at Ultra, and off on a GPU without compute shaders.",
            },
            Field {
                name: "MasterVolume",
                ty: "number",
                doc: "A multiplier on everything the game plays, from 0 (silent) to 1 (as mixed, the default). Unlike the graphics settings it's the game's: save slots keep it (as the SaveService setting `Audio/MasterVolume`), and the default audio settings UI has a slider for it.",
            },
            Field {
                name: "MouseSensitivity",
                ty: "number",
                doc: "How fast the mouse turns the built-in controllers' camera: 1 is the usual speed, from 0.1 to 10 (a number outside is brought in). nil sets it back to 1. Kept as the SaveService setting `Look/MouseSensitivity`, beside the rebinds, so save slots keep it.",
            },
            Field {
                name: "GamepadLookSensitivity",
                ty: "number",
                doc: "How fast a controller's Look stick turns the built-in controllers' camera: 1 is the usual speed, from 0.1 to 10. nil sets it back to 1. Kept as the SaveService setting `Look/GamepadLookSensitivity`.",
            },
            Field {
                name: "InvertLook",
                ty: "boolean",
                doc: "True swaps up and down when the mouse or a stick looks round with the built-in controllers' camera. Kept as the SaveService setting `Look/InvertLook`.",
            },
            Field {
                name: "CameraMotion",
                ty: "number",
                doc: "How much of a first-person controller's BodyCamera motion the player sees, from 0 (the camera holds still) to 1 (all of it, the usual). The game menu's Camera motion slider sets it, for players who feel sick. nil sets it back to 1. Kept as the SaveService setting `Look/CameraMotion`.",
            },
            Field {
                name: "CloudQuality",
                ty: "EnumCloudQuality",
                doc: "How Lighting's Clouds are drawn: Low as a flat sheet, Medium, High and Ultra looked through in 16, 32 or 64 steps (High and Ultra with fine detail and light traced toward the sun). Every quality casts the same shadows.",
            },
            Field {
                name: "GrassDetail",
                ty: "EnumGrassDetail",
                doc: "How far a Terrain's GrassLayers stay full before they thin out, and how far they're drawn: Low, Medium, High or Ultra, the preset's own by default. Higher hides the ground under far grass and costs more.",
            },
            Field {
                name: "DepthOfField",
                ty: "EnumDepthOfField",
                doc: "How a DepthOfFieldEffect blurs: Off, Low (16 samples per pixel) or High (32). Off at Low, Low at Medium, High above.",
            },
            Field {
                name: "Vignette",
                ty: "boolean",
                doc: "Whether a VignetteEffect is drawn. Off at Low, on above.",
            },
            Field {
                name: "FilmGrain",
                ty: "boolean",
                doc: "Whether a FilmGrainEffect is drawn. Off at Low, on above.",
            },
            Field {
                name: "ChromaticAberration",
                ty: "boolean",
                doc: "Whether a ChromaticAberrationEffect is drawn. Off at Low, on above.",
            },
            Field {
                name: "Sharpen",
                ty: "boolean",
                doc: "Whether a SharpenEffect is drawn. Off at Low, on above.",
            },
            Field {
                name: "SunRays",
                ty: "boolean",
                doc: "Whether a SunRaysEffect is drawn. Off at Low, on above.",
            },
            Field {
                name: "LensFlare",
                ty: "boolean",
                doc: "Whether a LensFlareEffect is drawn (it also needs bloom). Off at Low, on above.",
            },
            Field {
                name: "MotionBlur",
                ty: "EnumMotionBlur",
                doc: "How a MotionBlurEffect streaks what moves: Off, Low (8 samples per pixel) or High (16). Off at Low, Low at Medium, High above.",
            },
            Field {
                name: "Upscaler",
                ty: "EnumUpscaler",
                doc: "How the scene is taken to the screen's size below 100% render scale: Automatic (Temporal with TAA, FSR1 otherwise), FSR1 (an edge-adaptive upscale and sharpen of the finished picture, the cheapest) or Temporal (TAA drawn at the screen's size, sharper; it makes anti-aliasing TAA). Automatic at every preset.",
            },
            Field {
                name: "UpscalingMode",
                ty: "EnumUpscalingMode",
                doc: "The render scale by name: Native (100%), Quality (67%), Balanced (59%), Performance (50%) or UltraPerformance (33%). Setting one sets RenderScale; any other scale reads as Custom, and setting Custom leaves the scale as it is. Nil goes back to the preset's scale.",
            },
            Field {
                name: "UpscaleSharpness",
                ty: "number",
                doc: "How much the upscale sharpens, 0 to 1 (1 the most). 0.9, FSR's default, at every preset. Nil goes back to it.",
            },
            Field {
                name: "DisplayMode",
                ty: "EnumDisplayMode",
                doc: "How the game's window shows: Windowed (a window with a title bar), Fullscreen (the whole screen, in the display's own mode where the system allows it) or Borderless (a borderless window filling the screen, so switching away is instant). The player applies a change at once and keeps it for this computer. Nil goes back to Windowed. Only where DisplayModeSupported.",
            },
            Field {
                name: "DisplayModeSupported",
                ty: "boolean",
                doc: "Read only. Whether DisplayMode does anything here: true in a built game's player, false in the editor's Play, whose window the editor's Play button chooses.",
            },
            Field {
                name: "XRActive",
                ty: "boolean",
                doc: "Read only. Whether the game is being played in a VR headset. The XR settings below only do anything while it is; a settings menu shows them only then.",
            },
            Field {
                name: "XRMoveMode",
                ty: "EnumXRMoveMode",
                doc: "How the move stick moves someone in a headset: Teleport (push the stick to point an arc at where to stand, turn it to choose the way to face, let go to be there; the default) or Smooth (walk on the stick). Like every XR setting it is the player's own: the player applies a change at once and keeps it for this computer, and nil goes back to the default.",
            },
            Field {
                name: "XRTeleportStyle",
                ty: "EnumXRTeleportStyle",
                doc: "How a teleport arrives: Blink (the view fades out, and in again there; the default) or Dash (the view glides there fast).",
            },
            Field {
                name: "XRTeleportReach",
                ty: "number",
                doc: "How far a teleport reaches across the ground, in meters, kept within 2 to 20. 8 by default.",
            },
            Field {
                name: "XRMoveDirection",
                ty: "EnumXRMoveDirection",
                doc: "Which way forward on the stick walks in Smooth: Head (the way the player looks; the default) or Hand (the way the hand on the move stick points).",
            },
            Field {
                name: "XRTurnMode",
                ty: "EnumXRTurnMode",
                doc: "How the turn stick turns the player: Snap (XRSnapAngle at a flick; the default) or Smooth (round at XRTurnSpeed while it's held).",
            },
            Field {
                name: "XRSnapAngle",
                ty: "number",
                doc: "A snap turn's angle in degrees, kept within 15 to 90. 45 by default.",
            },
            Field {
                name: "XRTurnSpeed",
                ty: "number",
                doc: "A smooth turn's speed with the stick held over, in degrees a second, kept within 30 to 360. 120 by default.",
            },
            Field {
                name: "XRVignette",
                ty: "EnumXRVignette",
                doc: "How far the edges of the view darken while the player walks on the stick, dashes or turns smoothly, which settles the stomach: Off, Light (the default) or Strong.",
            },
            Field {
                name: "XRMoveHand",
                ty: "EnumXRHand",
                doc: "The hand whose stick moves the player: Left (the default) or Right, a left-handed player's choice. The other hand's stick turns them and its trigger clicks the game's UI first.",
            },
            Field {
                name: "XRSeated",
                ty: "boolean",
                doc: "Whether the player plays sitting down: their eyes are lifted to where a standing character's are, and crouching for real doesn't crouch the character. False by default.",
            },
            Field {
                name: "XRHandGuides",
                ty: "boolean",
                doc: "Whether a see-through hand beside each of the player's bare hands shows the gestures that hand can make (pinch to click, teleport, turn, the palm menu), each until it has been done three times. True by default; nil goes back to true.",
            },
            Field {
                name: "HardwareRayTracing",
                ty: "boolean",
                doc: "Whether the GPU is opened with hardware ray tracing, which every RayTraced setting needs. Off unless the player or the game turned it on (a project can make it the default on GPUs that can, in Settings > This project). A change is saved at once but takes effect at the game's next start: compare with RayTracingActive to tell the player to restart. Nil goes back to the default.",
            },
            Field {
                name: "RayTracingSupported",
                ty: "boolean",
                doc: "Read only. Whether this GPU can trace rays in hardware, whether or not it was opened with them: offer HardwareRayTracing only where this is true.",
            },
            Field {
                name: "RayTracingActive",
                ty: "boolean",
                doc: "Read only. Whether the GPU was opened with hardware ray tracing this run, so the RayTraced settings draw. False after HardwareRayTracing is turned on until the game starts again.",
            },
            Field {
                name: "RayTracedShadows",
                ty: "EnumRayTracedShadows",
                doc: "Hardware ray traced sun shadows: Off, Low (1 ray per pixel), Medium (2) or High (4). Off at every preset. With Hardware ray tracing off (the player's setting) or on a GPU that can't ray trace, it reads as chosen but the shadow maps are drawn. Lighting's ShadowSoftness still sets how soft they are.",
            },
            Field {
                name: "RayTracedShadowResolution",
                ty: "EnumRayTracedShadowResolution",
                doc: "How many pixels ray traced sun shadows trace from: Half (one of each 2 × 2, about a quarter of the rays; every preset) or Full (sharper edges, much slower).",
            },
            Field {
                name: "RayTracingDistance",
                ty: "number",
                doc: "How far from the camera ray traced effects see, in units (50 to 5000): farther items are left out of the ray traced scene. 150 at Low, 250 at Medium, 400 at High, 800 at Ultra. nil goes back to the preset's.",
            },
            Field {
                name: "RayTracedAmbientOcclusion",
                ty: "EnumRayTracedAmbientOcclusion",
                doc: "Hardware ray traced ambient occlusion: Off, Low (2 rays per pixel), Medium (4) or High (8). Off at every preset. On, ambient occlusion is drawn even with AmbientOcclusion off, and things off screen darken corners too. With Hardware ray tracing off (the player's setting) or on a GPU that can't ray trace, it reads as chosen but only AmbientOcclusion's screen-space occlusion is drawn.",
            },
            Field {
                name: "RayTracedGlobalIllumination",
                ty: "EnumRayTracedGlobalIllumination",
                doc: "Ray traced global illumination: Off, Low (128 light probes a frame, 64 rays each), Medium (256, 128 rays) or High (512, 256 rays); a quarter of them traced, the rest relit from what their rays last found. Off at every preset. On, light probes are traced with rays each frame, so bounced light follows the sun, lamps and moving parts: a grid that follows the camera (so no LightProbeVolume is needed) and the world's LightProbeVolumes. With Hardware ray tracing off (the player's setting) or on a GPU that can't ray trace, the rays are traced in software instead: slower (Low suits it), with leaves' holes guessed. Only a GPU without compute shaders keeps the bakes (or real-time GI, as set).",
            },
            Field {
                name: "RayTracedReflections",
                ty: "EnumRayTracedReflections",
                doc: "Hardware ray traced reflections on glossy surfaces: Off, Low (surfaces smoother than 0.15 roughness, traced at half size), Medium (smoother than 0.3) or High (smoother than 0.5). Off at every preset. On, a smooth part mirrors what's around it, even off the screen, fading into the reflection probes as it gets rougher; see-through parts, water and terrain keep the probes. With Hardware ray tracing off (the player's setting) or on a GPU that can't ray trace, it reads as chosen but only the reflection probes are used.",
            },
        ],
        operators: &[],
        methods: &[],
    },
    ValueType {
        class: "Tween",
        doc: "Properties moving to goals, made by `TweenService:Create`. Each frame it sets them, so their change events fire; a newer tween on the same property of the same Instance cancels it.",
        fields: &[
            Field {
                name: "PlaybackState",
                ty: "EnumPlaybackState",
                doc: "Where it is: Begin, Delayed, Playing, Paused, Completed or Cancelled (read-only).",
            },
            Field {
                name: "Completed",
                ty: "Signal",
                doc: "Fires when it reaches its goals, or is canceled, with how it ended: `function(playbackState) ... end`.",
            },
            Field {
                name: "Instance",
                ty: "Instance",
                doc: "The Instance it moves (read-only).",
            },
            Field {
                name: "TweenInfo",
                ty: "TweenInfo",
                doc: "How it plays (read-only).",
            },
        ],
        operators: &[],
        methods: &[
            Function {
                name: "Play",
                doc: "Starts it from where the properties are now (after its DelayTime), or carries on after Pause.",
                params: &[],
                returns: "()",
            },
            Function {
                name: "Pause",
                doc: "Holds it where it is; Play carries on from there.",
                params: &[],
                returns: "()",
            },
            Function {
                name: "Cancel",
                doc: "Stops it where it is, and fires Completed with `Enum.PlaybackState.Cancelled`. Playing it again starts over from there.",
                params: &[],
                returns: "()",
            },
        ],
    },
    ValueType {
        class: "ProgressTracker",
        doc: "Work being done, counted out of a total or as named steps, from a ProgressBar's `Track` or `Watch`. Every bar following it shows how far it's got by itself, and a Label given to `Track` says the step: `local loading = bar:Track({\"Map\", \"Sounds\"}, status)`. Pass it to another bar's `Track` for both to follow it.",
        fields: &[
            Field {
                name: "Done",
                ty: "number",
                doc: "How much is done (read-only: use Set, Advance or Begin).",
            },
            Field {
                name: "Total",
                ty: "number",
                doc: "How much there is to do; 0 while it isn't known, and the bars following it show an indeterminate animation (read-only).",
            },
            Field {
                name: "Fraction",
                ty: "number",
                doc: "Done over Total, from 0 to 1 (read-only).",
            },
            Field {
                name: "Step",
                ty: "string",
                doc: "The name of the step under way, or \"\" (read-only).",
            },
            Field {
                name: "Finished",
                ty: "boolean",
                doc: "True once it's completed or failed; after that, Set, Advance and Begin do nothing (read-only).",
            },
            Field {
                name: "Error",
                ty: "string",
                doc: "Why it failed, or \"\" (read-only).",
            },
            Field {
                name: "Changed",
                ty: "Signal",
                doc: "Fires each time it moves, with how far and the step: `function(fraction, step) ... end`.",
            },
            Field {
                name: "Completed",
                ty: "Signal",
                doc: "Fires once, when Done reaches Total or Complete is called.",
            },
            Field {
                name: "Failed",
                ty: "Signal",
                doc: "Fires once, when Fail is called or a step of Run errors, with why: `function(message) ... end`.",
            },
        ],
        operators: &[],
        methods: &[
            Function {
                name: "Set",
                doc: "Sets how much is done, and the total if given. Reaching the total completes it.",
                params: &[("done", "number"), ("total?", "number")],
                returns: "()",
            },
            Function {
                name: "Advance",
                doc: "Counts `amount` more done (1 if left out). Reaching the total completes it.",
                params: &[("amount?", "number")],
                returns: "()",
            },
            Function {
                name: "Begin",
                doc: "Starts the step named `step`: it's shown on the label, and when it's one of the names given to Track, the steps before it count as done.",
                params: &[("step", "string")],
                returns: "()",
            },
            Function {
                name: "Complete",
                doc: "Finishes it: the bars fill, the label says Done and Completed fires. Does nothing once finished.",
                params: &[],
                returns: "()",
            },
            Function {
                name: "Fail",
                doc: "Stops it where it is: the label shows `message` and Failed fires. Does nothing once finished.",
                params: &[("message?", "string")],
                returns: "()",
            },
            Function {
                name: "Run",
                doc: "Runs `work` in order, each function given the tracker, counting one step done after each: a function, a list of functions, or a list of `{name, function}` pairs whose names are shown as each starts. A step that errors fails the tracker and stops there. Returns true when every step ran, else false and why: `local ok, why = loading:Run({{\"Map\", loadMap}, {\"Sounds\", loadSounds}})`.",
                params: &[("work", "((ProgressTracker) -> ()) | {any}")],
                returns: "(boolean, string?)",
            },
        ],
    },
    ValueType {
        class: "TweenInfo",
        doc: "How a tween plays, from `TweenInfo.new`. Read-only.",
        fields: &[
            Field {
                name: "Time",
                ty: "number",
                doc: "Seconds to reach the goals.",
            },
            Field {
                name: "EasingStyle",
                ty: "EnumEasingStyle",
                doc: "The shape of the motion: Linear, or one of the clip key easings (Sine, Quad, Cubic, Back, Bounce, Elastic).",
            },
            Field {
                name: "EasingDirection",
                ty: "EnumEasingDirection",
                doc: "Which end of the motion is eased: In (the start), Out (the end) or InOut (both).",
            },
            Field {
                name: "RepeatCount",
                ty: "number",
                doc: "How many more times it plays after the first; -1 repeats forever.",
            },
            Field {
                name: "Reverses",
                ty: "boolean",
                doc: "Whether each play goes back to the start after reaching the goals.",
            },
            Field {
                name: "DelayTime",
                ty: "number",
                doc: "Seconds to wait after Play before it starts.",
            },
        ],
        operators: &[],
        methods: &[],
    },
    ValueType {
        class: "InputObject",
        doc: "One input, as `InputService`'s events and `ActionService`'s actions get it.",
        fields: &[
            Field {
                name: "KeyCode",
                ty: "EnumKeyCode",
                doc: "Which key or controller button, such as `Enum.KeyCode.W` or `Enum.KeyCode.ButtonA` (`Thumbstick1` for the left stick), or `Unknown` for the mouse and touches.",
            },
            Field {
                name: "UserInputType",
                ty: "EnumUserInputType",
                doc: "What it came from: `Keyboard`, `MouseButton1` to `MouseButton3`, `MouseMovement`, `MouseWheel`, `Touch`, or a controller (`Gamepad1` to `Gamepad4`).",
            },
            Field {
                name: "UserInputState",
                ty: "EnumUserInputState",
                doc: "`Begin` when it went down, `Change` when it moved, `End` when it came up.",
            },
            Field {
                name: "Position",
                ty: "Vector3",
                doc: "Where the mouse or finger is, in pixels from the window's top left (Z is the wheel's notches), or a stick's position (-1 to 1, up positive).",
            },
            Field {
                name: "Delta",
                ty: "Vector3",
                doc: "How far it moved: the mouse in pixels, right and down positive, or a stick.",
            },
        ],
        operators: &[],
        methods: &[],
    },
    ValueType {
        class: "RaycastResult",
        doc: "Where `world:Raycast` (or a shape cast) first met a collider, or nil when it missed.",
        fields: &[
            Field {
                name: "Instance",
                ty: "Instance",
                doc: "The Part, MeshPart or Terrain the ray hit.",
            },
            Field {
                name: "Position",
                ty: "Vector3",
                doc: "The point of contact, in units.",
            },
            Field {
                name: "Normal",
                ty: "Vector3",
                doc: "The surface direction at the hit, pointing out.",
            },
            Field {
                name: "Distance",
                ty: "number",
                doc: "How far along the ray the hit is, in units.",
            },
        ],
        operators: &[],
        methods: &[],
    },
    ValueType {
        class: "Ray",
        doc: "A half-line from `Origin` along `Direction`, from `Camera:ScreenPointToRay`.",
        fields: &[
            Field {
                name: "Origin",
                ty: "Vector3",
                doc: "Where it starts.",
            },
            Field {
                name: "Direction",
                ty: "Vector3",
                doc: "Which way it goes, one unit long. Multiply it for `world:Raycast`: `world:Raycast(ray.Origin, ray.Direction * 500)`.",
            },
            Field {
                name: "Unit",
                ty: "Ray",
                doc: "The same ray: its Direction is already one unit long.",
            },
        ],
        operators: &[],
        methods: &[],
    },
    ValueType {
        class: "Mouse",
        doc: "The mouse in the world, from `Players.LocalPlayer:GetMouse()`. ClientScripts only.",
        fields: &[
            Field {
                name: "X",
                ty: "number",
                doc: "Pixels from the view's left edge.",
            },
            Field {
                name: "Y",
                ty: "number",
                doc: "Pixels from the view's top edge.",
            },
            Field {
                name: "UnitRay",
                ty: "Ray",
                doc: "The ray from the camera through the mouse (`CurrentCamera:ScreenPointToRay`).",
            },
            Field {
                name: "Target",
                ty: "Instance?",
                doc: "The part under the mouse: the first collider along UnitRay within 1000 units, or nil.",
            },
            Field {
                name: "Hit",
                ty: "Transform",
                doc: "Where UnitRay first meets a collider, or the point 1000 units along it.",
            },
        ],
        operators: &[],
        methods: &[],
    },
];

/// Fields every Instance has. Properties come from `core` instead.
pub(super) const INSTANCE_FIELDS: &[Field] = &[
    Field {
        name: "Name",
        ty: "string",
        doc: "The Instance's name. Children can be found by name: `world.Block`.",
    },
    Field {
        name: "ClassName",
        ty: "string",
        doc: "The Instance's class, such as `\"Part\"`. Read-only.",
    },
    Field {
        name: "Parent",
        ty: "Instance?",
        doc: "The Instance this one is inside, or nil. Setting it moves the Instance.",
    },
    Field {
        name: "StreamingState",
        ty: "EnumItem",
        doc: "Whether this Instance is on this device: Enum.StreamingState.StreamedIn, or StreamedOut for one world streaming took away (or a Model whose contents are away). Works on an Instance that isn't there, so it never errors. Read-only.",
    },
];

/// Narrower forms of a method that luau-lsp tries first, as (owner,
/// method, signature after the name). `WaitForChild` without a timeout
/// never gives nil, so `world:WaitForChild("Car"):WaitForChild("Seat")`
/// isn't a "could be nil" error; with one it can. Only the definitions file
/// has them: the API reference shows the method's one full form.
pub(super) const OVERLOADS: &[(&str, &str, &str)] =
    &[("Instance", "WaitForChild", "(self, name: string): Instance")];

pub(super) const INSTANCE_METHODS: &[Function] = &[
    Function {
        name: "FindFirstChild",
        doc: "The first child with this name, or nil. With `recursive`, searches every descendant.",
        params: &[("name", "string"), ("recursive?", "boolean")],
        returns: "Instance?",
    },
    Function {
        name: "GetPropertyChangedSignal",
        doc: "An event that fires when this one property (or `Name` or `Parent`) gets a different value. The handler gets nothing: read the property to see its new value.",
        params: &[("property", "string")],
        returns: "Signal",
    },
    Function {
        name: "FindFirstChildOfClass",
        doc: "The first child whose class is exactly `className`, or nil.",
        params: &[("className", "string")],
        returns: "Instance?",
    },
    Function {
        name: "FindFirstChildWhichIsA",
        doc: "The first child that `IsA(className)`, or nil. With `recursive`, searches every descendant.",
        params: &[("className", "string"), ("recursive?", "boolean")],
        returns: "Instance?",
    },
    Function {
        name: "FindFirstAncestor",
        doc: "The nearest Instance above this one with this name, or nil.",
        params: &[("name", "string")],
        returns: "Instance?",
    },
    Function {
        name: "FindFirstAncestorOfClass",
        doc: "The nearest Instance above this one whose class is exactly `className`, or nil.",
        params: &[("className", "string")],
        returns: "Instance?",
    },
    Function {
        name: "FindFirstAncestorWhichIsA",
        doc: "The nearest Instance above this one that `IsA(className)`, or nil.",
        params: &[("className", "string")],
        returns: "Instance?",
    },
    Function {
        name: "WaitForChild",
        doc: "The child with this name, waiting (as `task.wait` does) until there is one. With `timeout`, gives nil after that many seconds. Without one, warns once after 5 seconds and keeps waiting.",
        params: &[("name", "string"), ("timeout?", "number")],
        returns: "Instance?",
    },
    Function {
        name: "GetChildren",
        doc: "The Instances directly inside this one, in order.",
        params: &[],
        returns: "{Instance}",
    },
    Function {
        name: "GetDescendants",
        doc: "Every Instance inside this one, parents before their children.",
        params: &[],
        returns: "{Instance}",
    },
    Function {
        name: "IsA",
        doc: "Whether this Instance's class is `className` or inherits from it: a Part and a MeshPart are both a `\"BasePart\"`, and everything is an `\"Instance\"`.",
        params: &[("className", "string")],
        returns: "boolean",
    },
    Function {
        name: "IsDescendantOf",
        doc: "Whether this Instance is somewhere inside `ancestor`.",
        params: &[("ancestor", "Instance")],
        returns: "boolean",
    },
    Function {
        name: "IsAncestorOf",
        doc: "Whether `descendant` is somewhere inside this Instance.",
        params: &[("descendant", "Instance")],
        returns: "boolean",
    },
    Function {
        name: "GetFullName",
        doc: "The names from the service down to this Instance, joined by dots, such as `\"World.Model.Part\"`.",
        params: &[],
        returns: "string",
    },
    Function {
        name: "Clone",
        doc: "A copy of this Instance and everything inside it, with no Parent. A copied Script starts once it's put where scripts run (the World or ServerScripts; a ClientScript also in PlayerScripts or Players). Services can't be cloned.",
        params: &[],
        returns: "Instance",
    },
    Function {
        name: "Destroy",
        doc: "Removes this Instance and everything inside it for good, firing `Destroying` first. Its Parent can't be set again, and a script inside it stops. Services can't be destroyed; destroying twice is harmless.",
        params: &[],
        returns: "()",
    },
    Function {
        name: "ClearAllChildren",
        doc: "Destroys every child of this Instance (except services).",
        params: &[],
        returns: "()",
    },
    Function {
        name: "SetAttribute",
        doc: "Sets the attribute `name` to `value`: a boolean, number, string, Vector3, Vector2, Color, Span2, Transform or EnumItem; nil removes it. Names are 1 to 100 letters, digits and underscores. Attributes are saved with the world, in prefabs and in save slots, and copied by `Clone`.",
        params: &[("name", "string"), ("value", "any")],
        returns: "()",
    },
    Function {
        name: "GetAttribute",
        doc: "The value of the attribute `name`, or nil if it has none.",
        params: &[("name", "string")],
        returns: "any",
    },
    Function {
        name: "GetAttributes",
        doc: "Every attribute, as a table from name to value.",
        params: &[],
        returns: "{ [string]: any }",
    },
    Function {
        name: "GetAttributeChangedSignal",
        doc: "An event that fires when the attribute `name` gets a different value or is removed. The handler gets nothing: read it with `GetAttribute`.",
        params: &[("name", "string")],
        returns: "Signal",
    },
    Function {
        name: "AddTag",
        doc: "Gives this Instance the tag `tag` (same as `TagService:AddTag`). Adding a tag it has does nothing.",
        params: &[("tag", "string")],
        returns: "()",
    },
    Function {
        name: "RemoveTag",
        doc: "Takes the tag `tag` off this Instance (same as `TagService:RemoveTag`).",
        params: &[("tag", "string")],
        returns: "()",
    },
    Function {
        name: "HasTag",
        doc: "Whether this Instance has the tag `tag`.",
        params: &[("tag", "string")],
        returns: "boolean",
    },
    Function {
        name: "HasTagUnder",
        doc: "Whether this Instance has the tag `prefix` or one under it: a dot makes the hierarchy, so `\"Status\"` matches `Status.Stunned` (not `StatusBar`).",
        params: &[("prefix", "string")],
        returns: "boolean",
    },
    Function {
        name: "GetTags",
        doc: "This Instance's tags, in the order they were added.",
        params: &[],
        returns: "{string}",
    },
];

/// What each event every Instance has means (`core`'s `INSTANCE_EVENTS`).
/// A test checks they match.
pub(super) const INSTANCE_EVENT_DOCS: &[(&str, &str)] = &[
    (
        "Changed",
        "Fires when a property (or `Name` or `Parent`) gets a different value, whether a script, physics or the editor changed it. The handler gets the property's name: `function(property) ... end`.",
    ),
    (
        "ChildAdded",
        "Fires when an Instance is put inside this one. The handler gets the child.",
    ),
    (
        "ChildRemoved",
        "Fires when an Instance is taken out of this one. The handler gets the child.",
    ),
    (
        "DescendantAdded",
        "Fires when an Instance is put anywhere inside this one, once for it and once for each Instance inside it. The handler gets that descendant.",
    ),
    (
        "DescendantRemoving",
        "Fires when an Instance is taken out from anywhere inside this one, once for it and once for each Instance inside it. The handler gets that descendant.",
    ),
    (
        "AncestryChanged",
        "Fires when this Instance or one of its ancestors gets a new Parent. The handler gets the Instance that moved and its new Parent (nil when it was taken out or destroyed).",
    ),
    (
        "Destroying",
        "Fires once when `Destroy` is called on this Instance or one of its ancestors, while it can still be read.",
    ),
    (
        "StreamedIn",
        "Fires on a device when world streaming brings this Instance back, or a Model's contents arrive. Connect to it on a Model that's still away, or a part kept from before it went.",
    ),
    (
        "StreamedOut",
        "Fires on a device when world streaming takes this Instance away, or a Model's contents leave.",
    ),
    (
        "AttributeChanged",
        "Fires when an attribute gets a different value or is removed. The handler gets the attribute's name.",
    ),
];

/// What `part.Touched` and other events are.
pub(super) const SIGNAL_DOC: &str =
    "An event, such as `part.Touched`. Connect a function to run it every time the event fires.";

pub(super) const SIGNAL_METHODS: &[Function] = &[
    Function {
        name: "Connect",
        doc: "Runs `callback` every time the event fires, each time as its own task (so it may `task.wait`). Returns a Connection for stopping it.",
        params: &[("callback", "(...any) -> ()")],
        returns: "Connection",
    },
    Function {
        name: "Once",
        doc: "Runs `callback` the next time the event fires, then disconnects it, as its own task. Returns a Connection, so it can be stopped before then.",
        params: &[("callback", "(...any) -> ()")],
        returns: "Connection",
    },
    Function {
        name: "Wait",
        doc: "Pauses the script until the event next fires, and returns the values the event gave its handlers: `local otherPart = part.Touched:Wait()`. A script that stops while waiting never carries on.",
        params: &[],
        returns: "...any",
    },
];

pub(super) const CONNECTION_DOC: &str = "A function connected to an event, returned by `Connect`.";

pub(super) const CONNECTION_FIELDS: &[Field] = &[Field {
    name: "Connected",
    ty: "boolean",
    doc: "True until `Disconnect` is called (or the Instance is destroyed).",
}];

pub(super) const CONNECTION_METHODS: &[Function] = &[Function {
    name: "Disconnect",
    doc: "Stops the function from running when the event fires again. Calling it twice is harmless.",
    params: &[],
    returns: "()",
}];

/// Globals that are Instances: name, Luau type, description.
pub(super) const INSTANCE_GLOBALS: &[(&str, &str, &str)] = &[
    (
        "game",
        "Game",
        "The root of the game. Every service is inside it.",
    ),
    (
        "world",
        "World",
        "The service that holds the 3D world (same as `game.World`).",
    ),
    (
        "script",
        "Script | ClientScript | ModuleScript",
        "The Script, ClientScript or ModuleScript that is running this code.",
    ),
];

/// Global functions the engine adds or replaces.
pub(super) const GLOBAL_FUNCTIONS: &[Function] = &[
    Function {
        name: "require",
        doc: "Runs a ModuleScript (a `.module.lua` file, such as `require(game.SharedStorage.Utils)`) the first time, and returns what it returned. Later calls on the same side return the same value.",
        // `Instance`, not `ModuleScript`: a child found by name could be any
        // class (see the Instance indexer), and `require` checks it when it runs.
        params: &[("module", "Instance")],
        returns: "any",
    },
    Function {
        name: "warn",
        doc: "Writes its values to the Output as `print` does, but as a warning (amber), after the script and line that called it: `warn(\"low on ammo\")` in line 3 of `scripts/Gun.server.lua` writes `scripts/Gun.server.lua:3: low on ammo`.",
        params: &[("...", "any")],
        returns: "()",
    },
];

/// Methods only some classes have.
const PART_CFRAME_DOC: &str =
    "Its Position and Orientation as one Transform. Setting it sets both; it isn't saved itself.";
const GET_PIVOT_DOC: &str = "Where it turns and moves from: a part's own Transform, or for a Model the center of the box around its parts, unturned.";
const APPLY_IMPULSE_DOC: &str = "Pushes the part through its center of mass: its velocity changes by `impulse` divided by its assembly's mass (`AssemblyMass`, which is `GetMass()` for a part alone). Pushes in one frame add up. Anchored parts don't move.";
const CONNECTED_PARTS_DOC: &str = "The part, then the parts welded to it by an enabled WeldConstraint; with `recursive` true, every part in its assembly.";
const SET_OWNER_DOC: &str = "Scripts only (Phase 66): `player`'s device simulates this part's whole assembly from now on, so it responds at once for them, and the server sees what it does; nil gives it back to the server. An anchored part has no owner (an error).";
const GET_OWNER_DOC: &str = "Scripts only: the Player whose device simulates this part's assembly now, or nil for the server. An anchored part has no owner (an error).";
const SET_AUTO_DOC: &str = "Scripts only: the engine chooses who simulates this part's assembly: the player driving a VehicleSeat in it, else the nearest player within 40 units, else the server.";
const GET_AUTO_DOC: &str =
    "Scripts only: true after SetNetworkOwnershipAuto, until SetNetworkOwner.";
const ROOT_PART_DOC: &str = "The root of its assembly: an anchored part if there is one, then one that isn't Massless, then the largest. A part alone is its own root.";
const APPLY_IMPULSE_AT_DOC: &str = "Pushes the part at `position` in the world: it speeds up as `ApplyImpulse` would, and an impulse off its center of mass also spins it.";
const APPLY_ANGULAR_DOC: &str = "Spins the part: its `AssemblyAngularVelocity` changes by `impulse` (radians a second times inertia) through its inertia.";
const APPLY_FORCE_DOC: &str = "Pushes the part's assembly with `force` for `seconds` (one physics step, 1/60 s, if left out): its `AssemblyLinearVelocity` changes by force times time over its mass. To push steadily, call it every Update with that frame's time, or use a VectorForce.";
const APPLY_TORQUE_DOC: &str = "Turns the part's assembly with `torque` for `seconds` (one physics step if left out): its `AssemblyAngularVelocity` changes by torque times time through its inertia. To turn steadily, call it every Update with that frame's time, or use a Torque.";
const LINEAR_MOMENTUM_DOC: &str =
    "Its assembly's mass times its `AssemblyLinearVelocity`: how hard it is to stop. Read-only.";
const GET_MASS_DOC: &str = "Its density times its volume: a 1×1×1 Plastic block weighs 1. MeshParts weigh their collision shape.";
const ASSEMBLY_MASS_DOC: &str = "The mass of everything moving with it: the parts welded into its assembly, except Massless ones (a part alone keeps its own mass). Read-only.";
const CENTER_OF_MASS_DOC: &str =
    "Where its mass is centered, in the world: the middle of a block or ball. Read-only.";
const CURRENT_PHYSICAL_DOC: &str = "The physical properties in use: `CustomPhysicalProperties`, or its Material's when that's nil. Read-only.";
const PIVOT_TO_DOC: &str = "Moves and turns it so its pivot is at `target`. A Model's parts all move together and keep their places relative to each other.";

const UNION_ASYNC_DOC: &str = "Joins the part and `parts` into one solid and returns it as a new UnionPart (its Parent is nil), with this part's look and physics. CutterParts among `parts` are cut out. The work runs in the background and the script waits for it. Parts, MeshParts and unions can be mixed, imported models with holes included; each face keeps its part's look. Errors, saying why, if a part's model can't be loaded. `options.CollisionFidelity` sets the union's.";
const SUBTRACT_ASYNC_DOC: &str = "Cuts every one of `parts` out of the part and returns what's left as a new UnionPart (its Parent is nil), with this part's look and physics: a crater where a ball was. The work runs in the background and the script waits for it. Errors, saying why, if a part isn't a closed solid or nothing is left. `options.CollisionFidelity` sets the union's.";
const INTERSECT_ASYNC_DOC: &str = "Keeps only where the part and all of `parts` overlap, as a new UnionPart (its Parent is nil), with this part's look and physics. The work runs in the background and the script waits for it. Errors, saying why, if a part isn't a closed solid or they don't overlap. `options.CollisionFidelity` sets the union's.";

pub(super) const CLASS_METHODS: &[(ClassName, Function)] = &[
    (
        ClassName::VariantSet,
        Function {
            name: "Activate",
            doc: "Scripts only (engineering toolkit M6): makes the Variant named `name` the set's active one, or none for nil. What the one before changed is put back first, then the new one's overrides set their properties and its ShowLayers and HideLayers switch data layers on and off. Every player sees the change. Errors if the set has no such Variant.",
            params: &[("name", "string?")],
            returns: "()",
        },
    ),
    (
        ClassName::VariantSet,
        Function {
            name: "GetActive",
            doc: "The set's active Variant, or nil when none is. Variants stay on the server, so on a player's device this is nil: read the set's ActiveVariant for the name, which every device sees.",
            params: &[],
            returns: "Variant?",
        },
    ),
    (
        ClassName::DataLayerService,
        Function {
            name: "SetLayerActive",
            doc: "Scripts only (roadmap R16.4): switches the layer `name` on or off. Off, each topmost Instance tagged with it moves inside the layer, out of the game; on, each goes back under its old parent at its old place (one whose parent was destroyed meanwhile goes with it). An Instance in two layers stays out while either is off. Errors if there's no such layer.",
            params: &[("name", "string"), ("active", "boolean")],
            returns: "()",
        },
    ),
    (
        ClassName::DataLayerService,
        Function {
            name: "IsLayerActive",
            doc: "True if the layer `name` is on (its Active). Works on both sides. Errors if there's no such layer.",
            params: &[("name", "string")],
            returns: "boolean",
        },
    ),
    (
        ClassName::TextChatService,
        Function {
            name: "SendMessage",
            doc: "ClientScripts only (Phase 67): sends `text` as this device's player, as the chat window's Enter does. The server's OnIncomingMessage may change or drop it; then every device's MessageReceived fires.",
            params: &[("text", "string")],
            returns: "()",
        },
    ),
    (
        ClassName::TextChatService,
        Function {
            name: "DisplaySystemMessage",
            doc: "Shows `text` in the chat as the game's, with no player's name: from a Script on every device, from a ClientScript on this one.",
            params: &[("text", "string")],
            returns: "()",
        },
    ),
    (
        ClassName::Part,
        Function {
            name: "UnionAsync",
            doc: UNION_ASYNC_DOC,
            params: &[("parts", "{Instance}"), ("options", "{[string]: any}?")],
            returns: "UnionPart",
        },
    ),
    (
        ClassName::Part,
        Function {
            name: "SubtractAsync",
            doc: SUBTRACT_ASYNC_DOC,
            params: &[("parts", "{Instance}"), ("options", "{[string]: any}?")],
            returns: "UnionPart",
        },
    ),
    (
        ClassName::Part,
        Function {
            name: "IntersectAsync",
            doc: INTERSECT_ASYNC_DOC,
            params: &[("parts", "{Instance}"), ("options", "{[string]: any}?")],
            returns: "UnionPart",
        },
    ),
    (
        ClassName::MeshPart,
        Function {
            name: "UnionAsync",
            doc: UNION_ASYNC_DOC,
            params: &[("parts", "{Instance}"), ("options", "{[string]: any}?")],
            returns: "UnionPart",
        },
    ),
    (
        ClassName::MeshPart,
        Function {
            name: "SubtractAsync",
            doc: SUBTRACT_ASYNC_DOC,
            params: &[("parts", "{Instance}"), ("options", "{[string]: any}?")],
            returns: "UnionPart",
        },
    ),
    (
        ClassName::MeshPart,
        Function {
            name: "IntersectAsync",
            doc: INTERSECT_ASYNC_DOC,
            params: &[("parts", "{Instance}"), ("options", "{[string]: any}?")],
            returns: "UnionPart",
        },
    ),
    (
        ClassName::Seat,
        Function {
            name: "Sit",
            doc: "Sits `controller`'s character on the seat at its next step, even if the seat is Disabled. Whoever sat there stands up, and the character leaves any other seat.",
            params: &[("controller", "Instance")],
            returns: "()",
        },
    ),
    (
        ClassName::Part,
        Function {
            name: "GetConnectedParts",
            doc: CONNECTED_PARTS_DOC,
            params: &[("recursive", "boolean?")],
            returns: "{Instance}",
        },
    ),
    (
        ClassName::Part,
        Function {
            name: "GetRootPart",
            doc: ROOT_PART_DOC,
            params: &[],
            returns: "Instance",
        },
    ),
    (
        ClassName::MeshPart,
        Function {
            name: "GetConnectedParts",
            doc: CONNECTED_PARTS_DOC,
            params: &[("recursive", "boolean?")],
            returns: "{Instance}",
        },
    ),
    (
        ClassName::MeshPart,
        Function {
            name: "GetRootPart",
            doc: ROOT_PART_DOC,
            params: &[],
            returns: "Instance",
        },
    ),
    (
        ClassName::Camera,
        Function {
            name: "ScreenPointToRay",
            doc: "`CurrentCamera` only: the ray from the camera through pixel `x`, `y` (from the view's top left, like `GetMouseLocation`), starting `depth` units (0 if left out) in front.",
            params: &[("x", "number"), ("y", "number"), ("depth", "number?")],
            returns: "Ray",
        },
    ),
    (
        ClassName::Camera,
        Function {
            name: "ViewportPointToRay",
            doc: "`CurrentCamera` only: the same as ScreenPointToRay; nothing covers part of the screen.",
            params: &[("x", "number"), ("y", "number"), ("depth", "number?")],
            returns: "Ray",
        },
    ),
    (
        ClassName::Camera,
        Function {
            name: "WorldToScreenPoint",
            doc: "`CurrentCamera` only: where `point` shows, in pixels from the view's top left (Z: units in front of the camera, negative behind it), and whether it's on screen. Put a UI element there with `Span2.fromOffset(at.X, at.Y)`.",
            params: &[("point", "Vector3")],
            returns: "(Vector3, boolean)",
        },
    ),
    (
        ClassName::Camera,
        Function {
            name: "WorldToViewportPoint",
            doc: "`CurrentCamera` only: the same as WorldToScreenPoint.",
            params: &[("point", "Vector3")],
            returns: "(Vector3, boolean)",
        },
    ),
    (
        ClassName::Camera,
        Function {
            name: "Shake",
            doc: "`CurrentCamera` only: shakes the view for `duration` seconds, fading out, on top of any CameraType. An `intensity` of 1 moves it about a quarter of a unit and turns it a degree; shakes add up.",
            params: &[("intensity", "number"), ("duration", "number")],
            returns: "()",
        },
    ),
    (
        ClassName::Player,
        Function {
            name: "GetMouse",
            doc: "ClientScripts only: the mouse in the world, with the part under it (`Target`).",
            params: &[],
            returns: "Mouse",
        },
    ),
    (
        ClassName::Part,
        Function {
            name: "GetPivot",
            doc: GET_PIVOT_DOC,
            params: &[],
            returns: "Transform",
        },
    ),
    (
        ClassName::Part,
        Function {
            name: "PivotTo",
            doc: PIVOT_TO_DOC,
            params: &[("target", "Transform")],
            returns: "()",
        },
    ),
    (
        ClassName::MeshPart,
        Function {
            name: "GetPivot",
            doc: GET_PIVOT_DOC,
            params: &[],
            returns: "Transform",
        },
    ),
    (
        ClassName::MeshPart,
        Function {
            name: "PivotTo",
            doc: PIVOT_TO_DOC,
            params: &[("target", "Transform")],
            returns: "()",
        },
    ),
    (
        ClassName::Fracture,
        Function {
            name: "Shatter",
            doc: "Replaces the part with its pieces before the next physics step, flying away from `point` (the part's middle if nil) at up to `force` ÷ the part's mass units a second: that much for the nearest pieces, half for the farthest. Fires Shattered. In Progressive DamageMode it lets every piece go, the ones still standing included. Does nothing until Generate has made the pieces.",
            params: &[("point", "Vector3?"), ("force", "number?")],
            returns: "()",
        },
    ),
    (
        ClassName::Fracture,
        Function {
            name: "Damage",
            doc: "A Progressive Fracture (DamageMode) takes a hit at `point` with `amount` as its force before the next physics step, as an impact would: the pieces near it take damage, falling off to none about two pieces' size away, and break off past Strength or part where their damage passes ConnectionStrength times the face they share. What no longer reaches a support falls as one welded piece. Fires Shattered when the part first breaks. Does nothing to a Fracture in Shatter mode, or until Generate has made the pieces.",
            params: &[("point", "Vector3"), ("amount", "number")],
            returns: "()",
        },
    ),
    (
        ClassName::Fighter,
        Function {
            name: "Attack",
            doc: "Attacks: the next attack of the combo playing, or the moveset's first from rest; `name` starts that attack instead (such as \"Hook\"). Pressed a little early, it waits for the moment it can. In a ClientScript only the player's own character's Fighter.",
            params: &[("name", "string?")],
            returns: "()",
        },
    ),
    (
        ClassName::Fighter,
        Function {
            name: "HeavyAttack",
            doc: "A heavy attack: the combo's heavy finisher, or the moveset's heavy attack from rest.",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::Fighter,
        Function {
            name: "Block",
            doc: "Raises the guard (true, the default) or lowers it (false). A guard raised just before a blow arrives parries it.",
            params: &[("held", "boolean?")],
            returns: "()",
        },
    ),
    (
        ClassName::TitleScreen,
        Function {
            name: "Show",
            doc: "LocalScripts: shows it again to this device's player (with HoldPlayer, holding them still until they press Start again).",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::TitleScreen,
        Function {
            name: "Hide",
            doc: "LocalScripts: hides it, as pressing Start does (Started fires on the server).",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::GameResult,
        Function {
            name: "Win",
            doc: "Scripts on the server: `player` wins this round, as reaching the goal does (Won fires).",
            params: &[("player", "Player")],
            returns: "()",
        },
    ),
    (
        ClassName::GameResult,
        Function {
            name: "Lose",
            doc: "Scripts on the server: `player` loses this round, as running out of Health does (Lost fires).",
            params: &[("player", "Player")],
            returns: "()",
        },
    ),
    (
        ClassName::Mechanism,
        Function {
            name: "Open",
            doc: "Scripts only: opens it, unless it's locked or needs power it hasn't got. Returns whether it's opening (true if it already was).",
            params: &[],
            returns: "boolean",
        },
    ),
    (
        ClassName::Mechanism,
        Function {
            name: "Close",
            doc: "Scripts only: closes it, unless it needs power it hasn't got (a locked one can still be closed by a script). Returns whether it's closing.",
            params: &[],
            returns: "boolean",
        },
    ),
    (
        ClassName::Mechanism,
        Function {
            name: "Toggle",
            doc: "Scripts only: opens it if it's closed and closes it if it's open, as a player's prompt does but with no Denied. Returns whether it moved.",
            params: &[],
            returns: "boolean",
        },
    ),
    (
        ClassName::Mechanism,
        Function {
            name: "Lock",
            doc: "Scripts only: turns IsLocked on, so it stays as it is. Fires StateChanged with \"Locked\".",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::Mechanism,
        Function {
            name: "Unlock",
            doc: "Scripts only: turns IsLocked off. Fires StateChanged with \"Unlocked\".",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::PlanOpening,
        Function {
            name: "Close",
            doc: "Scripts only: closes the door, even a locked one. Returns true.",
            params: &[],
            returns: "boolean",
        },
    ),
    (
        ClassName::PlanOpening,
        Function {
            name: "Toggle",
            doc: "Scripts only: opens the door if it's shut and shuts it if it's open; a locked door stays shut. Returns whether it moved. (To open it, set IsOpen or call Toggle: its Open property is how far it stands ajar.)",
            params: &[],
            returns: "boolean",
        },
    ),
    (
        ClassName::PlanOpening,
        Function {
            name: "Lock",
            doc: "Scripts only: turns IsLocked on, so players can't open it. Fires StateChanged with \"Locked\".",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::PlanOpening,
        Function {
            name: "Unlock",
            doc: "Scripts only: turns IsLocked off. Fires StateChanged with \"Unlocked\".",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::Ability,
        Function {
            name: "CanActivate",
            doc: "Whether it can activate now, and if not, why: it's cooling down, it's active, its holder has one of its BlockedByTags, doesn't meet its Requires, or hasn't CostAmount of its CostAttribute.",
            params: &[],
            returns: "(boolean, string?)",
        },
    ),
    (
        ClassName::Ability,
        Function {
            name: "Activate",
            doc: "From a Script: activates it if it can (spends the cost, starts the cooldown, fires Activated) and returns whether it did. From a ClientScript: asks the server, which checks again, and returns whether it asked; the ability bar's sweep starts at once.",
            params: &[],
            returns: "boolean",
        },
    ),
    (
        ClassName::Ability,
        Function {
            name: "Cancel",
            doc: "Scripts only: ends it early if it's active, taking off its GrantsTags and firing Ended with true. The cooldown carries on.",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::Model,
        Function {
            name: "ApplyEffect",
            doc: "Scripts only: puts a copy of the Effect `effect` on this Model and returns it. Applying it again does what its StackPolicy says: by default it adds a stack to the copy already here (up to its MaxStacks) and starts its Duration over. `source` (who or what applied it) becomes the copy's Source. An instant Effect changes at once and returns nil.",
            params: &[("effect", "Effect"), ("source", "Instance?")],
            returns: "Effect?",
        },
    ),
    (
        ClassName::Model,
        Function {
            name: "RemoveEffectsFrom",
            doc: "Scripts only: removes the Effects on this Model whose Source is `source`, taking their changes back at once, and returns how many.",
            params: &[("source", "Instance")],
            returns: "number",
        },
    ),
    (
        ClassName::Model,
        Function {
            name: "GetStatBase",
            doc: "The base of the stat `name` (an attribute, or its Health's or character controller's number property, as Effects find it): while lasting Effects modify it, the value it has without them; otherwise its value. `GetAttribute` reads the current value.",
            params: &[("name", "string")],
            returns: "number",
        },
    ),
    (
        ClassName::Model,
        Function {
            name: "SetStatBase",
            doc: "Scripts only: sets the base of the stat `name`. Its current value is worked out again from the lasting Effects on it: (base + Adds) × Multiplies. With none, it's the same as setting the value.",
            params: &[("name", "string"), ("base", "number")],
            returns: "()",
        },
    ),
    (
        ClassName::Health,
        Function {
            name: "TakeDamage",
            doc: "Takes `amount` from Health (never below 0), unless it's Invulnerable or already dead. Fires HealthChanged, then Damaged with `amount` and `source`, then Died if it reached 0. Starts the RegenDelay wait again.",
            params: &[("amount", "number"), ("source", "Instance?")],
            returns: "()",
        },
    ),
    (
        ClassName::Inventory,
        Function {
            name: "GetItems",
            doc: "The Tools in it, in hotbar order, the one in hand included.",
            params: &[],
            returns: "{Tool}",
        },
    ),
    (
        ClassName::Inventory,
        Function {
            name: "Add",
            doc: "Puts `tool` in it, taking it out of any other Inventory first. Returns false, leaving the Tool where it is, when it already holds Capacity Tools; true if it's in it.",
            params: &[("tool", "Tool")],
            returns: "boolean",
        },
    ),
    (
        ClassName::Inventory,
        Function {
            name: "Remove",
            doc: "Takes `tool` out of it (out of the hand first), leaving its Parent nil. Returns false if it wasn't in it.",
            params: &[("tool", "Tool")],
            returns: "boolean",
        },
    ),
    (
        ClassName::Inventory,
        Function {
            name: "Equip",
            doc: "Puts `tool`, which must be in it, in the character's right hand, putting away the one there. Fires Unequipped and Equipped, and sets the character's Animator's `Equipped` Bool parameter if it has one.",
            params: &[("tool", "Tool")],
            returns: "()",
        },
    ),
    (
        ClassName::Inventory,
        Function {
            name: "UnequipAll",
            doc: "Puts away the Tool in hand, if any, firing its Unequipped.",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::Tool,
        Function {
            name: "Drop",
            doc: "Takes it out of its Inventory (and the hand) and puts its Handle on the ground in front of the character, in the World. The character picks it up again once it has stepped off it and touches it. Returns false if it's not carried or CanBeDropped is off.",
            params: &[],
            returns: "boolean",
        },
    ),
    (
        ClassName::Part,
        Function {
            name: "SetNetworkOwner",
            doc: SET_OWNER_DOC,
            params: &[("player", "Instance?")],
            returns: "()",
        },
    ),
    (
        ClassName::Part,
        Function {
            name: "GetNetworkOwner",
            doc: GET_OWNER_DOC,
            params: &[],
            returns: "Instance?",
        },
    ),
    (
        ClassName::Part,
        Function {
            name: "SetNetworkOwnershipAuto",
            doc: SET_AUTO_DOC,
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::Part,
        Function {
            name: "GetNetworkOwnershipAuto",
            doc: GET_AUTO_DOC,
            params: &[],
            returns: "boolean",
        },
    ),
    (
        ClassName::MeshPart,
        Function {
            name: "SetNetworkOwner",
            doc: SET_OWNER_DOC,
            params: &[("player", "Instance?")],
            returns: "()",
        },
    ),
    (
        ClassName::MeshPart,
        Function {
            name: "GetNetworkOwner",
            doc: GET_OWNER_DOC,
            params: &[],
            returns: "Instance?",
        },
    ),
    (
        ClassName::MeshPart,
        Function {
            name: "SetNetworkOwnershipAuto",
            doc: SET_AUTO_DOC,
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::MeshPart,
        Function {
            name: "GetNetworkOwnershipAuto",
            doc: GET_AUTO_DOC,
            params: &[],
            returns: "boolean",
        },
    ),
    (
        ClassName::Player,
        Function {
            name: "Kick",
            doc: "Scripts only (Phase 67): takes the player out of the game. Their device's NetworkService.ConnectionFailed fires with `reason` (\"You were kicked from the game.\" without one), and PlayerRemoving fires here. Kicking the player on this device ends the game, with the reason.",
            params: &[("reason", "string?")],
            returns: "()",
        },
    ),
    (
        ClassName::Player,
        Function {
            name: "RequestStreamAroundAsync",
            doc: "Loads what's around `position` for this player and waits until it's there, before a teleport (world streaming, Phase 80). With streaming off it carries on at once. What's loaded stays for 10 seconds, so teleport soon after: `player:RequestStreamAroundAsync(spot) character:PivotTo(Transform.new(spot))`.",
            params: &[("position", "Vector3")],
            returns: "()",
        },
    ),
    (
        ClassName::Player,
        Function {
            name: "LoadCharacter",
            doc: "Scripts only: gives the player a new character. The old one (if any) leaves the World, fires CharacterRemoving and is destroyed; a copy of the StarterCharacter stands on one of the player's team's SpawnPoints (or a Neutral one), chosen at random, with a ForceField for its Duration, and CharacterAdded fires. With no SpawnPoint it stands at the origin and Output warns.",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::Players,
        Function {
            name: "GetPlayers",
            doc: "Every Player in the game.",
            params: &[],
            returns: "{Player}",
        },
    ),
    (
        ClassName::Players,
        Function {
            name: "GetPlayerFromCharacter",
            doc: "The Player whose Character is `character`, or nil if none matches.",
            params: &[("character", "Instance?")],
            returns: "Player?",
        },
    ),
    (
        ClassName::Team,
        Function {
            name: "GetPlayers",
            doc: "The Players on this team (their Team is it, and Neutral is off).",
            params: &[],
            returns: "{Player}",
        },
    ),
    (
        ClassName::Humanoid,
        Function {
            name: "MoveTo",
            doc: "Walks the character to `position` along a path on the navigation mesh, by its controller's MoveDirection, and fires MoveToFinished(true) when it's there (within half a unit across the ground), or MoveToFinished(false) if there's no path, 8 seconds pass or it dies. With `part`, it walks to the place `position` was relative to the part, as the part moves. A new MoveTo, or Move, replaces it.",
            params: &[("position", "Vector3"), ("part", "(Part | MeshPart)?")],
            returns: "()",
        },
    ),
    (
        ClassName::Humanoid,
        Function {
            name: "Move",
            doc: "Sets the controller's MoveDirection to `direction` across the ground (relative to where the camera looks if `relativeToCamera`, on the client), and stops any MoveTo. A zero vector stops.",
            params: &[("direction", "Vector3"), ("relativeToCamera", "boolean?")],
            returns: "()",
        },
    ),
    (
        ClassName::Humanoid,
        Function {
            name: "Jump",
            doc: "Jumps once from the ground (the controller's Jump).",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::Humanoid,
        Function {
            name: "TakeDamage",
            doc: "Its Health's TakeDamage(amount, source).",
            params: &[("amount", "number"), ("source", "Instance?")],
            returns: "()",
        },
    ),
    (
        ClassName::Humanoid,
        Function {
            name: "EquipTool",
            doc: "Puts `tool` in the character's Inventory (an error if it's full) and in its hand.",
            params: &[("tool", "Tool")],
            returns: "()",
        },
    ),
    (
        ClassName::Humanoid,
        Function {
            name: "UnequipTools",
            doc: "Puts away the Tool in hand (its Inventory's UnequipAll).",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::Humanoid,
        Function {
            name: "GetState",
            doc: "The character's state, as of the last frame (Running before the first).",
            params: &[],
            returns: "EnumItem",
        },
    ),
    (
        ClassName::Humanoid,
        Function {
            name: "ChangeState",
            doc: "Asks for a state: Running stands it up (off a Seat, out of PlatformStand, its Ragdolls off), Jumping jumps, Ragdoll turns its Ragdolls on, and Dead sets its Health to 0. The others follow the character and are an error.",
            params: &[("state", "EnumItem")],
            returns: "()",
        },
    ),
    (
        ClassName::HumanoidDescription,
        Function {
            name: "GetParameter",
            doc: "The value of the base model's parameter `id` (`height`, `build`, `nose_width`, ...): the description's, or the parameter's default when it holds none. An error for a parameter the base model hasn't.",
            params: &[("id", "string")],
            returns: "number",
        },
    ),
    (
        ClassName::HumanoidDescription,
        Function {
            name: "SetParameter",
            doc: "Sets the parameter `id` to `value`, kept within the parameter's range (5 for a parameter from -1 to 1 is 1). An error for a parameter the base model hasn't, or a number that isn't finite.",
            params: &[("id", "string"), ("value", "number")],
            returns: "()",
        },
    ),
    (
        ClassName::HumanoidDescription,
        Function {
            name: "GetItems",
            doc: "What it wears, in order: for each item its ID in the character library (`axcenity/tee`), the slot it's worn in (nil for an item the library hasn't) and its variant, if one was chosen.",
            params: &[],
            returns: "{ { Id: string, Slot: string?, Variant: string? } }",
        },
    ),
    (
        ClassName::HumanoidDescription,
        Function {
            name: "SetItem",
            doc: "Puts the library's item `id` in `slot`, as its variant `variant` if given, in place of what the slot holds (a slot that holds several keeps them). An item worn already stays where it is and only its variant changes. An error if the library has no such item, it doesn't fit the base model, `slot` isn't the item's slot, or it has no such variant.",
            params: &[("slot", "string"), ("id", "string"), ("variant", "string?")],
            returns: "()",
        },
    ),
    (
        ClassName::HumanoidDescription,
        Function {
            name: "RemoveItem",
            doc: "Takes off every item in `slot` (`hair` for a bald head). An error for a slot the base model hasn't.",
            params: &[("slot", "string")],
            returns: "()",
        },
    ),
    (
        ClassName::HumanoidDescription,
        Function {
            name: "SetMaterialValue",
            doc: "Sets the value `name` of the base model's material `slot` (`Skin`, `Iris`, `Brow`, ...): a number such as the skin's `melanin`, or a Color such as its `tint`. Values change the material as it was made, they don't replace its maps, and the neutral value changes nothing. An error for a material the base model hasn't, a value its shading model hasn't, the wrong kind of value, or a number outside the value's range.",
            params: &[
                ("slot", "string"),
                ("name", "string"),
                ("value", "number | Color"),
            ],
            returns: "()",
        },
    ),
    (
        ClassName::Humanoid,
        Function {
            name: "ApplyDescription",
            doc: "Makes the character look like `description`: its body takes the description's shape, the parts it wears are put on inside its `Body` (and those it no longer wears taken off), and its body sliders and material values are set. The character keeps a copy inside the Avatar, which is applied again wherever the world is loaded or replicated. An item that can't be worn is left out with a warning. An error, changing nothing, if the Avatar isn't in a character's Model, the character has no skinned `Body`, or the project's character library (`assets/characters/`) hasn't the description's base model.",
            params: &[("description", "AvatarLook")],
            returns: "()",
        },
    ),
    (
        ClassName::Humanoid,
        Function {
            name: "GetAppliedDescription",
            doc: "A new copy of the description the character has applied, with no Parent, or nil if it has none. Change it and call ApplyDescription to change the character.",
            params: &[],
            returns: "AvatarLook?",
        },
    ),
    (
        ClassName::Players,
        Function {
            name: "CreateAvatarFromLook",
            doc: "A new character that looks like `description`, for an NPC or a preview: a copy of the game's StarterCharacter with the description applied. Its Parent is nil: name it, place it and put it in the World. An error if the game has no StarterCharacter (PlayerSetup's StarterCharacter names no prefab) or the description can't be applied.",
            params: &[("description", "AvatarLook")],
            returns: "Model",
        },
    ),
    (
        ClassName::Health,
        Function {
            name: "Heal",
            doc: "Adds `amount` to Health, up to MaxHealth, and fires HealthChanged. Does nothing once it's dead (Health 0): set Health to bring it back.",
            params: &[("amount", "number")],
            returns: "()",
        },
    ),
    (
        ClassName::Ragdoll,
        Function {
            name: "ApplyImpulse",
            doc: "Pushes the body of the bone named `bone` (`\"Head\"` finds `rig:Head`) through its center of mass: its velocity changes by `impulse` over its mass. Turn the ragdoll on in the same frame (or before) for the push to knock it.",
            params: &[("bone", "string"), ("impulse", "Vector3")],
            returns: "()",
        },
    ),
    (
        ClassName::Ragdoll,
        Function {
            name: "Hit",
            doc: "A blow of `impulse` (mass times velocity) to the body of the bone named `bone`, landing at `point` in the world (or the body's middle when nil). While the ragdoll is off, the character flinches away from it as a body of its weight would, joint by joint from that body up to the waist, and springs back to its animation in about half a second (scaled by HitReaction; a flinch never turns a joint more than about 35°). While it's on, it's a push at that point, like ApplyImpulseAtPosition. To knock the character down, turn the ragdoll on and hit it.",
            params: &[
                ("bone", "string"),
                ("impulse", "Vector3"),
                ("point", "Vector3?"),
            ],
            returns: "()",
        },
    ),
    (
        ClassName::Part,
        Function {
            name: "ApplyImpulse",
            doc: APPLY_IMPULSE_DOC,
            params: &[("impulse", "Vector3")],
            returns: "()",
        },
    ),
    (
        ClassName::Part,
        Function {
            name: "ApplyImpulseAtPosition",
            doc: APPLY_IMPULSE_AT_DOC,
            params: &[("impulse", "Vector3"), ("position", "Vector3")],
            returns: "()",
        },
    ),
    (
        ClassName::Part,
        Function {
            name: "ApplyAngularImpulse",
            doc: APPLY_ANGULAR_DOC,
            params: &[("impulse", "Vector3")],
            returns: "()",
        },
    ),
    (
        ClassName::Part,
        Function {
            name: "ApplyForce",
            doc: APPLY_FORCE_DOC,
            params: &[("force", "Vector3"), ("seconds", "number?")],
            returns: "()",
        },
    ),
    (
        ClassName::Part,
        Function {
            name: "ApplyTorque",
            doc: APPLY_TORQUE_DOC,
            params: &[("torque", "Vector3"), ("seconds", "number?")],
            returns: "()",
        },
    ),
    (
        ClassName::Part,
        Function {
            name: "GetMass",
            doc: GET_MASS_DOC,
            params: &[],
            returns: "number",
        },
    ),
    (
        ClassName::MeshPart,
        Function {
            name: "ApplyImpulse",
            doc: APPLY_IMPULSE_DOC,
            params: &[("impulse", "Vector3")],
            returns: "()",
        },
    ),
    (
        ClassName::MeshPart,
        Function {
            name: "ApplyImpulseAtPosition",
            doc: APPLY_IMPULSE_AT_DOC,
            params: &[("impulse", "Vector3"), ("position", "Vector3")],
            returns: "()",
        },
    ),
    (
        ClassName::MeshPart,
        Function {
            name: "ApplyAngularImpulse",
            doc: APPLY_ANGULAR_DOC,
            params: &[("impulse", "Vector3")],
            returns: "()",
        },
    ),
    (
        ClassName::MeshPart,
        Function {
            name: "ApplyForce",
            doc: APPLY_FORCE_DOC,
            params: &[("force", "Vector3"), ("seconds", "number?")],
            returns: "()",
        },
    ),
    (
        ClassName::MeshPart,
        Function {
            name: "ApplyTorque",
            doc: APPLY_TORQUE_DOC,
            params: &[("torque", "Vector3"), ("seconds", "number?")],
            returns: "()",
        },
    ),
    (
        ClassName::MeshPart,
        Function {
            name: "GetMass",
            doc: GET_MASS_DOC,
            params: &[],
            returns: "number",
        },
    ),
    (
        ClassName::Model,
        Function {
            name: "GetPivot",
            doc: GET_PIVOT_DOC,
            params: &[],
            returns: "Transform",
        },
    ),
    (
        ClassName::Model,
        Function {
            name: "PivotTo",
            doc: PIVOT_TO_DOC,
            params: &[("target", "Transform")],
            returns: "()",
        },
    ),
    (
        ClassName::DataModel,
        Function {
            name: "GetService",
            doc: "The service with this class name, such as `\"Players\"`, `\"LoadFirst\"`, `\"RunService\"`, `\"SaveService\"`, `\"LevelService\"`, `\"NetworkService\"`, `\"ReplayService\"`, `\"ShieldService\"` (Scripts only), `\"LocalizationService\"`, `\"GuiService\"`, `\"Cleanup\"`, `\"HttpService\"`, `\"ContentProvider\"`, `\"DataService\"`, `\"DatabaseService\"` (Scripts only), `\"TravelService\"` (Scripts only), `\"HubService\"` (Scripts only), `\"DialogueService\"`, `\"QuestService\"`, `\"PathService\"`, `\"GameplayService\"`, `\"FactionService\"`, `\"ItemService\"`, `\"FirearmService\"`, `\"ConsoleService\"`, `\"PhysicsService\"`, `\"TweenService\"`, `\"TagService\"`, `\"UserGameSettings\"`, `\"XRService\"`, `\"InputService\"` or `\"ActionService\"`.",
            params: &[("className", "string")],
            returns: "Instance",
        },
    ),
    (
        ClassName::DataModel,
        Function {
            name: "FindService",
            doc: "Like GetService, but nil when there's no service with this name, instead of an error: `if game:FindService(\"QuestService\") then ... end`.",
            params: &[("className", "string")],
            returns: "Instance?",
        },
    ),
    (
        ClassName::RemoteFunction,
        Function {
            name: "InvokeServer",
            doc: "Asks the server: pauses until its `OnServerInvoke` returns (it gets this player first, then the arguments), and returns what it returned. An error there is raised here, with the server script's line. ClientScripts only.",
            params: &[("...", "any")],
            returns: "...any",
        },
    ),
    (
        ClassName::RemoteFunction,
        Function {
            name: "InvokeClient",
            doc: "Asks one player's device: pauses until its `OnClientInvoke` returns (it gets the arguments), and returns what it returned. An error there is raised here, with the ClientScript's line. A player who leaves first never answers, so the Script waits.",
            params: &[("player", "Player"), ("...", "any")],
            returns: "...any",
        },
    ),
    (
        ClassName::BindableEvent,
        Function {
            name: "Fire",
            doc: "Fires `Event` with the arguments, for scripts on this side.",
            params: &[("...", "any")],
            returns: "()",
        },
    ),
    (
        ClassName::BindableFunction,
        Function {
            name: "Invoke",
            doc: "Calls `OnInvoke` with the arguments and returns what it returns, waiting while it waits. Its errors are raised here.",
            params: &[("...", "any")],
            returns: "...any",
        },
    ),
    (
        ClassName::RemoteEvent,
        Function {
            name: "FireServer",
            doc: "Sends the arguments to the server, where `OnServerEvent` fires with this player first.",
            params: &[("...", "any")],
            returns: "()",
        },
    ),
    (
        ClassName::RemoteEvent,
        Function {
            name: "FireClient",
            doc: "Sends the arguments to one player, where `OnClientEvent` fires.",
            params: &[("player", "Player"), ("...", "any")],
            returns: "()",
        },
    ),
    (
        ClassName::RemoteEvent,
        Function {
            name: "FireAllClients",
            doc: "Sends the arguments to every player, where `OnClientEvent` fires.",
            params: &[("...", "any")],
            returns: "()",
        },
    ),
    (
        ClassName::Workspace,
        Function {
            name: "GetWaterAt",
            doc: "The water `position` is under, or nil: a Terrain's flood or painted water, or a WaterVolume, as physics and swimming see it. Instance is the Terrain or WaterVolume, Surface the world Y of its surface straight above (at rest, or on its waves when its WavePhysics is on), Depth how far under it the point is, Density its FluidDensity, Current its WaterCurrent, and Buoyancy and Swimmable its switches. Where waters overlap, the one with the higher Priority, then the higher surface.",
            params: &[("position", "Vector3")],
            returns: "{ Instance: Instance, Surface: number, Depth: number, Density: number, Current: Vector3, Buoyancy: boolean, Swimmable: boolean }?",
        },
    ),
    (
        ClassName::Workspace,
        Function {
            name: "Raycast",
            doc: "The first collider along `direction` from `origin`, or nil. The direction's length is how far the ray reaches. Hits sensors (`CanCollide` off) as well as solid parts and terrain, but not parts with `CanQuery` off. `params` (a `RaycastParams`) can pass by or keep to some parts, a collision group, or sensors. The result has Instance, Position, Normal and Distance.",
            params: &[
                ("origin", "Vector3"),
                ("direction", "Vector3"),
                ("params?", "RaycastParams"),
            ],
            returns: "RaycastResult?",
        },
    ),
    (
        ClassName::Workspace,
        Function {
            name: "Spherecast",
            doc: "Sweeps a ball of `radius` from `position` along `direction` (its length is how far) and returns the first part it meets, as `Raycast` does, or nil. Parts it starts inside aren't hit.",
            params: &[
                ("position", "Vector3"),
                ("radius", "number"),
                ("direction", "Vector3"),
                ("params?", "RaycastParams"),
            ],
            returns: "RaycastResult?",
        },
    ),
    (
        ClassName::Workspace,
        Function {
            name: "Blockcast",
            doc: "Sweeps a box of `size` placed at `cframe` along `direction` and returns the first part it meets, as `Raycast` does, or nil. Parts it starts inside aren't hit.",
            params: &[
                ("cframe", "Transform"),
                ("size", "Vector3"),
                ("direction", "Vector3"),
                ("params?", "RaycastParams"),
            ],
            returns: "RaycastResult?",
        },
    ),
    (
        ClassName::Workspace,
        Function {
            name: "Shapecast",
            doc: "Sweeps `part`'s own shape from where it is along `direction` and returns the first other part it meets, as `Raycast` does, or nil. The part doesn't move.",
            params: &[
                ("part", "Instance"),
                ("direction", "Vector3"),
                ("params?", "RaycastParams"),
            ],
            returns: "RaycastResult?",
        },
    ),
    (
        ClassName::Workspace,
        Function {
            name: "GetPartBoundsInBox",
            doc: "The parts whose bounding boxes overlap the box of `size` at `cframe`, in Explorer order. Terrain isn't listed.",
            params: &[
                ("cframe", "Transform"),
                ("size", "Vector3"),
                ("params?", "OverlapParams"),
            ],
            returns: "{Instance}",
        },
    ),
    (
        ClassName::Workspace,
        Function {
            name: "GetPartBoundsInRadius",
            doc: "The parts whose bounding boxes are within `radius` units of `position`, in Explorer order. Terrain isn't listed.",
            params: &[
                ("position", "Vector3"),
                ("radius", "number"),
                ("params?", "OverlapParams"),
            ],
            returns: "{Instance}",
        },
    ),
    (
        ClassName::Workspace,
        Function {
            name: "Blast",
            doc: "A blast at `position` before the next physics step, `force` (mass times units a second) at its middle falling off to nothing `radius` units away. Every breakable part in reach takes it as a hit: a Progressive Fracture's pieces take that much damage and what breaks off is thrown away from the blast; a Shatter one shatters when `force` over its mass passes its Threshold. Then every loose part in reach is pushed away from it, at most 60 units a second. Fires Shattered on what first breaks. Draws and sounds nothing: add a ParticleEmitter and a Sound for the look.",
            params: &[
                ("position", "Vector3"),
                ("radius", "number"),
                ("force", "number"),
            ],
            returns: "()",
        },
    ),
    (
        ClassName::Workspace,
        Function {
            name: "GetPartsInPart",
            doc: "The parts whose shapes overlap `part`'s, not counting it, in Explorer order: what's inside a trigger zone. Terrain isn't listed.",
            params: &[("part", "Instance"), ("params?", "OverlapParams")],
            returns: "{Instance}",
        },
    ),
    (
        ClassName::Workspace,
        Function {
            name: "SpawnDecal",
            doc: "Places a ProjectedDecal of the picture `texture` (a project path, such as \"assets/textures/hole.png\") at `cframe`, facing its LookVector, `size` units (a Vector3: width, height, depth; or a number for a cube), and returns it. It fades out over the last second of `lifetime` seconds (10 if left out) and is then destroyed. Past the World's MaxSpawnedDecals, the oldest goes first. For bullet holes: `world:SpawnDecal(\"assets/textures/hole.png\", Transform.lookAt(hit.Position, hit.Position + hit.Normal), 0.5, 20)`.",
            params: &[
                ("texture", "string"),
                ("cframe", "Transform"),
                ("size", "Vector3 | number"),
                ("lifetime?", "number"),
            ],
            returns: "Instance",
        },
    ),
    (
        ClassName::Lighting,
        Function {
            name: "TransitionToPreset",
            doc: "Eases the sky and the weather from how they are now to the environment preset `name` over `seconds` (0 if left out: at once, before the call returns), slowly at both ends. A preset is a built-in (\"Clear\", \"Evening\", \"Overcast\", \"Storm\", \"SnowDay\" or \"SnowNight\") or one of the project's own, `assets/environments/<name>.environment.json`, saved from the editor's Properties panel. It sets what the preset holds of Lighting (ClockTime, Exposure), its Atmosphere, Clouds, Weather and ColorCorrectionEffect, and the World's GlobalWind, and leaves everything else alone; values for something Lighting hasn't got (no Clouds, say) are skipped with a warning. Numbers, colors and the wind go straight there; rain turning to snow stops falling half way and starts again as snow. `clock` says which way ClockTime turns: \"Shortest\" (the default; 22 to 2 goes through midnight), \"Forward\" (as time passes) or \"Backward\". One transition runs at a time: calling it again takes over from where the world is at that moment, and StopPresetTransition leaves it there. A playing Sequence's keys win over it. The Weather still eases toward its own properties by its TransitionTime, so set that to 0 for rain and snow to follow the transition exactly. Call it from a Script for every player to see it. An unknown preset is an error.",
            params: &[
                ("name", "string"),
                ("seconds?", "number"),
                ("clock?", "string"),
            ],
            returns: "()",
        },
    ),
    (
        ClassName::ProgressBar,
        Function {
            name: "Track",
            doc: "Makes the bar follow work and returns its ProgressTracker: `steps` is a total (`bar:Track(10)`), a list of step names (`bar:Track({\"Map\", \"Sounds\", \"Players\"})`), nothing while the total isn't known (the bar is Indeterminate until it is), or another tracker, to follow that one too. `label`, a Label or Button, shows the step and how far (\"Sounds… 50%\"), then Done, or why it failed. The bar's Value goes from its MinValue to its MaxValue. It stops following whatever it followed before.",
            params: &[
                ("steps?", "number | {string} | ProgressTracker"),
                ("label?", "Instance"),
            ],
            returns: "ProgressTracker",
        },
    ),
    (
        ClassName::ProgressBar,
        Function {
            name: "Bind",
            doc: "Makes the bar show a number property of `instance` and keep showing it as it changes, and with `maxProperty` take its MaxValue from another: `bar:Bind(humanoid, \"Health\", \"MaxHealth\")`, `bar:Bind(player.scoreboard.XP, \"Value\")`. It stops following whatever it followed before.",
            params: &[
                ("instance", "Instance"),
                ("property", "string"),
                ("maxProperty?", "string"),
            ],
            returns: "()",
        },
    ),
    (
        ClassName::ProgressBar,
        Function {
            name: "Watch",
            doc: "Makes the bar fill a step each time `event` fires, full after `count` times, and returns the ProgressTracker counting them: `bar:Watch(remote.OnClientEvent, 5)`. `label` shows how far, as with Track. It stops listening once full.",
            params: &[
                ("event", "Signal"),
                ("count", "number"),
                ("label?", "Instance"),
            ],
            returns: "ProgressTracker",
        },
    ),
    (
        ClassName::ProgressBar,
        Function {
            name: "Unbind",
            doc: "Stops the bar following what Track, Bind or Watch gave it; it stays where it is.",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::Lighting,
        Function {
            name: "StopPresetTransition",
            doc: "Stops the transition TransitionToPreset started, leaving the sky and the weather where they've got to. Does nothing when none is under way.",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::Sound,
        Function {
            name: "Play",
            doc: "Plays this sound from the start, with its SoundId, Volume, PlaybackSpeed, Looped and Spatial, and sets Playing to true. Playing it again restarts it; stopping the game session stops all sounds.",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::Sound,
        Function {
            name: "Stop",
            doc: "Stops this sound and sets Playing to false. The next Play starts from the beginning.",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::Sound,
        Function {
            name: "Pause",
            doc: "Pauses this sound where it is (sets Playing to false). Resume carries on from there.",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::Animator,
        Function {
            name: "SetBool",
            doc: "Sets a Bool parameter, such as `IsGrounded`: something that stays true or false until it's changed.",
            params: &[("name", "string"), ("value", "boolean")],
            returns: "()",
        },
    ),
    (
        ClassName::Animator,
        Function {
            name: "GetBool",
            doc: "A Bool parameter's value.",
            params: &[("name", "string")],
            returns: "boolean",
        },
    ),
    (
        ClassName::Animator,
        Function {
            name: "SetNumber",
            doc: "Sets a Number parameter, such as `Speed`: a value that changes gradually, for conditions and blend trees.",
            params: &[("name", "string"), ("value", "number")],
            returns: "()",
        },
    ),
    (
        ClassName::Animator,
        Function {
            name: "GetNumber",
            doc: "A Number parameter's value.",
            params: &[("name", "string")],
            returns: "number",
        },
    ),
    (
        ClassName::Animator,
        Function {
            name: "SetTrigger",
            doc: "Sets a Trigger parameter, such as `Jump`: a one-time request, used up by the transition it starts.",
            params: &[("name", "string")],
            returns: "()",
        },
    ),
    (
        ClassName::Animator,
        Function {
            name: "ResetTrigger",
            doc: "Clears a Trigger that no transition has used yet.",
            params: &[("name", "string")],
            returns: "()",
        },
    ),
    (
        ClassName::FaceControls,
        Function {
            name: "SetExpression",
            doc: "Shows the expression `name` (a built-in one such as `\"Happy\"`, `\"Sad\"` or `\"Sleepy\"`, or a `*.expression.json` file's name or path) at `intensity` (0 to 1, 1 if left out), blending in over `duration` seconds (the expression's own time if left out). `options` may set `Weight` (0 to 1, how much it counts over the expressions under it), `Priority` (higher goes over lower; equal ones go in the order they were set) and `Asymmetry` (-1 shows only the left side, 1 only the right). Setting a shown expression again changes it.",
            params: &[
                ("name", "string"),
                ("intensity?", "number"),
                ("duration?", "number"),
                (
                    "options?",
                    "{ Weight: number?, Priority: number?, Asymmetry: number? }",
                ),
            ],
            returns: "()",
        },
    ),
    (
        ClassName::FaceControls,
        Function {
            name: "ClearExpression",
            doc: "Fades the expression `name` out over `duration` seconds (its own time if left out), or every expression if `name` is nil.",
            params: &[("name?", "string"), ("duration?", "number")],
            returns: "()",
        },
    ),
    (
        ClassName::FaceControls,
        Function {
            name: "GetExpressions",
            doc: "The expressions being shown, in the order they were set: each a table of `Name`, `Intensity`, `Weight`, `Priority` and `Asymmetry`.",
            params: &[],
            returns: "{ { Name: string, Intensity: number, Weight: number, Priority: number, Asymmetry: number } }",
        },
    ),
    (
        ClassName::FaceControls,
        Function {
            name: "SetOverride",
            doc: "Holds the control `control` (such as `\"Jaw_Open\"`) at `value` (0 to 1) over everything else on the Override layer, such as a character's mouth while eating; nil lets it go.",
            params: &[("control", "string"), ("value?", "number")],
            returns: "()",
        },
    ),
    (
        ClassName::FaceControls,
        Function {
            name: "ClearOverrides",
            doc: "Lets go of every control SetOverride holds.",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::FaceControls,
        Function {
            name: "SetLayer",
            doc: "Sets how the face layer `layer` (`\"Base\"`, `\"Expression\"`, `\"Dialogue\"`, `\"Procedural\"` or `\"Override\"`) goes over those under it: `weight` from 0 to 1 (1 if left out), `blend` `\"Override\"` (replaces, the default) or `\"Additive\"` (adds), and `mask`, the controls it may move: a group (`\"Eyes\"`, `\"Eyebrows\"`, `\"Mouth\"`, `\"CheeksAndNose\"`, `\"JawAndTongue\"`), a control, or a list of them; nil for all.",
            params: &[
                ("layer", "string"),
                ("weight?", "number"),
                ("blend?", "string"),
                ("mask?", "string | { string }"),
            ],
            returns: "()",
        },
    ),
    (
        ClassName::FaceControls,
        Function {
            name: "PlayLipSync",
            doc: "Plays the lip sync `path` (a `*.lipsync.json` file of timed visemes) on the face's Dialogue layer, through its VisemeMap. Given a Sound, it keeps time with it: it moves on only while the Sound plays (at its PlaybackSpeed) and fades out when the Sound has played and stopped, so call it just before `sound:Play()`. `options` may set `Speed` (1), `Weight` (0 to 1, how much it counts over the layers under it), `FadeTime` (seconds to fade in and out, 0.1) and `TimePosition` (where to start). A new line replaces the one playing.",
            params: &[
                ("path", "string"),
                ("sound?", "Sound"),
                (
                    "options?",
                    "{ Speed: number?, Weight: number?, FadeTime: number?, TimePosition: number? }",
                ),
            ],
            returns: "()",
        },
    ),
    (
        ClassName::FaceControls,
        Function {
            name: "Say",
            doc: "Says `text` on the face: its mouth shapes, the words said with weight and the pauses at punctuation are worked out from the words (mark a word to stress with `*stars*` or CAPITALS), and the line plays on the Dialogue layer as `PlayLipSync` would. `options` may set `Mood` (an expression the face wears under the mouth while it speaks, such as \"Happy\" or \"Angry\"), `Rate` (speaking speed, 1), `Weight` (0 to 1) and `Sound`, a voice line to keep time with (call it just before `sound:Play()`). Silent without a Sound, for speech bubbles and placeholder lines. Returns the line's length in seconds.",
            params: &[
                ("text", "string"),
                (
                    "options?",
                    "{ Mood: string?, Rate: number?, Weight: number?, Sound: Sound? }",
                ),
            ],
            returns: "number",
        },
    ),
    (
        ClassName::FaceControls,
        Function {
            name: "StopLipSync",
            doc: "Fades the lip sync out over `fadeTime` seconds (its own fade time if left out); the mouth goes back to the layers under it.",
            params: &[("fadeTime?", "number")],
            returns: "()",
        },
    ),
    (
        ClassName::FaceControls,
        Function {
            name: "GetLipSync",
            doc: "The lip sync playing, as a table of `Path`, `TimePosition`, `Speed`, `Weight` and `Sound` (if it keeps time with one), or nil.",
            params: &[],
            returns: "{ Path: string, TimePosition: number, Speed: number, Weight: number, Sound: Sound? }?",
        },
    ),
    (
        ClassName::Animator,
        Function {
            name: "SetTrajectory",
            doc: "Says where the character means to go, for its predicted path (motion matching): `velocity` in units a second across the ground, and the way to face (the way it goes if left out). It stays until `ClearTrajectory`; until then an Avatar doesn't set it from its controller.",
            params: &[("velocity", "Vector3"), ("facing?", "Vector3")],
            returns: "()",
        },
    ),
    (
        ClassName::Animator,
        Function {
            name: "ClearTrajectory",
            doc: "Forgets the velocity `SetTrajectory` gave; an Avatar's Animator follows its controller again.",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::Animator,
        Function {
            name: "GetTrajectory",
            doc: "The character's predicted path at the last frame: a list of points, the first for now and then a third, two thirds and one second ahead, each with `Time` (seconds ahead), `Position` and `Facing` (the way it looks). Empty while nothing says where it means to go.",
            params: &[],
            returns: "{ { Time: number, Position: Vector3, Facing: Vector3 } }",
        },
    ),
    (
        ClassName::Animator,
        Function {
            name: "SetLayerWeight",
            doc: "Sets how much the state machine layer named `name` counts, from 0 (not at all) to 1 (fully), fading there over `fadeTime` seconds (at once if left out), such as an `UpperBody` layer's reload over a run.",
            params: &[
                ("name", "string"),
                ("weight", "number"),
                ("fadeTime?", "number"),
            ],
            returns: "()",
        },
    ),
    (
        ClassName::Animator,
        Function {
            name: "GetLayerWeight",
            doc: "How much the state machine layer named `name` counts now, from 0 to 1 (0 for a layer the Animator hasn't started).",
            params: &[("name", "string")],
            returns: "number",
        },
    ),
    (
        ClassName::Animator,
        Function {
            name: "Play",
            doc: "Switches to the state named `state`, from its start, blending from the pose now over `blend` seconds (0.25 if left out; 0 snaps).",
            params: &[("state", "string"), ("blend?", "number")],
            returns: "()",
        },
    ),
    (
        ClassName::Animator,
        Function {
            name: "LoadAnimation",
            doc: "Loads `animation` (an Animation, whose Clip names the clip) on this Animator and returns an AnimationTrack to play, stop and blend over the state machine.",
            params: &[("animation", "Animation")],
            returns: "AnimationTrack",
        },
    ),
    (
        ClassName::Animator,
        Function {
            name: "GetPlayingAnimationTracks",
            doc: "The AnimationTracks loaded on this Animator that are playing now.",
            params: &[],
            returns: "{AnimationTrack}",
        },
    ),
    (
        ClassName::Sequence,
        Function {
            name: "Play",
            doc: "Plays it: from its start if it hasn't played, has ended or was stopped; from where it is if it's paused.",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::Sequence,
        Function {
            name: "Pause",
            doc: "Holds it where it is, with the camera and everything it keys still there. Play carries on.",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::Sequence,
        Function {
            name: "Stop",
            doc: "Stops it and goes back to its start: its clips, Sounds, fades, subtitles and levels go, and the camera comes back. Keyed properties stay where they are. Completed doesn't fire.",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::Spline,
        Function {
            name: "GetPositionAt",
            doc: "The point `t` of the way along the curve by distance: 0 is its first point, 1 its end (its first point again when Closed), 0.5 halfway along. Errors if it has no SplinePoint.",
            params: &[("t", "number")],
            returns: "Vector3",
        },
    ),
    (
        ClassName::Spline,
        Function {
            name: "GetTransformAt",
            doc: "Where the curve is `distance` units along it, facing the way it goes (upright, never rolled). A distance past an end is wrapped round a Closed spline and held at the end of an open one. Errors if it has no SplinePoint.",
            params: &[("distance", "number")],
            returns: "Transform",
        },
    ),
    (
        ClassName::Spline,
        Function {
            name: "GetClosestDistance",
            doc: "How far along the curve its point nearest `position` is, in units: pass it to GetTransformAt. Errors if it has no SplinePoint.",
            params: &[("position", "Vector3")],
            returns: "number",
        },
    ),
    (
        ClassName::FloorPlan,
        Function {
            name: "AddWalls",
            doc: "Adds a PlanWall from each corner to the next (and from the last back to the first when `closed`), so walls meeting at a corner share it, and returns them. Rooms aren't added: put a PlanRoom in each space.",
            params: &[("corners", "{Vector2}"), ("closed", "boolean?")],
            returns: "{PlanWall}",
        },
    ),
    (
        ClassName::FloorPlan,
        Function {
            name: "AddOpening",
            doc: "Cuts a door, window or opening built as the Floor Plan panel's preset named `preset` (\"Panel Door\", \"French Doors\", \"Casement\", \"Wide Opening\"...) into `wall`, its middle `offset` units along it from its Start, and returns it. Errors for a preset that doesn't exist or a wall from another plan.",
            params: &[
                ("wall", "PlanWall"),
                ("preset", "string"),
                ("offset", "number"),
            ],
            returns: "PlanOpening",
        },
    ),
    (
        ClassName::FloorPlan,
        Function {
            name: "FindRoom",
            doc: "The PlanRoom whose space (the smallest the walls close round) `point` on the plan is in, or nil. With ToPlan, which room a character stands in.",
            params: &[("point", "Vector2")],
            returns: "PlanRoom?",
        },
    ),
    (
        ClassName::FloorPlan,
        Function {
            name: "ToWorld",
            doc: "Where `point` on the plan is in the world, `up` units above the plan's ground (0 if left out).",
            params: &[("point", "Vector2"), ("up", "number?")],
            returns: "Vector3",
        },
    ),
    (
        ClassName::FloorPlan,
        Function {
            name: "ToPlan",
            doc: "Where `position` in the world is on the plan (X across, Y deep), whatever its height.",
            params: &[("position", "Vector3")],
            returns: "Vector2",
        },
    ),
    (
        ClassName::FloorPlan,
        Function {
            name: "GetQuantities",
            doc: "How much the plan is made of (its levels inside it not included), in `unit` (\"units\" if left out; \"mm\", \"cm\" and \"m\" give meters, \"in\" inches, \"ft\" and \"ft-in\" feet): `walls` (length, height, thickness, grossArea, openingsArea, netArea, volume, material), `rooms` (floorArea, ceilingArea, perimeter, paintArea, baseboard, crown), `openings`, `stairs` (risers, riser, treads, landings, handrail), `railings`, `trims`, `wallTotals` by material, a door and window `schedule` (alike openings counted, with their names as marks) and `phaseTotals` (walls, openings, floor area and stairs added up by renovation phase: Existing, Demolish, New; each wall, room, opening, stair and railing also has its `phase`). The editor's Quantities panel shows the same figures.",
            params: &[("unit", "string?")],
            returns: "{[string]: any}",
        },
    ),
    (
        ClassName::SurfacePaint,
        Function {
            name: "PaintAt",
            doc: "Paints `layer` (one of its PaintLayers, or its number: 1 for the first, 0 for the part's own look back) round `position` in the world, `radius` units across from its middle, with `strength` 0 to 1 (1 if left out) and a soft edge. Paint goes round the part's edges but never through to its back. Returns whether anything changed; it's saved in Data.",
            params: &[
                ("position", "Vector3"),
                ("radius", "number"),
                ("layer", "PaintLayer | number"),
                ("strength", "number?"),
            ],
            returns: "boolean",
        },
    ),
    (
        ClassName::SurfacePaint,
        Function {
            name: "Fill",
            doc: "Covers the whole part with `layer` (a PaintLayer or its number), by `amount` 0 to 1 (1 if left out). Returns whether anything changed.",
            params: &[("layer", "PaintLayer | number"), ("amount", "number?")],
            returns: "boolean",
        },
    ),
    (
        ClassName::SurfacePaint,
        Function {
            name: "Clear",
            doc: "Takes `layer` (a PaintLayer or its number) off everywhere, or all the paint if left out, so the part's own look shows. Returns whether anything changed.",
            params: &[("layer", "(PaintLayer | number)?")],
            returns: "boolean",
        },
    ),
    (
        ClassName::SurfacePaint,
        Function {
            name: "GetPaintAt",
            doc: "How much of `layer` (a PaintLayer or its number; 0 for the part's own look) covers the part at `position` in the world, 0 to 1, on its side nearest that point.",
            params: &[("position", "Vector3"), ("layer", "PaintLayer | number")],
            returns: "number",
        },
    ),
    (
        ClassName::Sketch,
        Function {
            name: "AddRectangle",
            doc: "Draws a rectangle `size` across (width, depth) round `center` on the sketch, its corners rounded by `cornerRadius` (0 if left out), and returns its SketchProfile. A shape inside another is a hole.",
            params: &[
                ("center", "Vector2"),
                ("size", "Vector2"),
                ("cornerRadius", "number?"),
            ],
            returns: "SketchProfile",
        },
    ),
    (
        ClassName::Sketch,
        Function {
            name: "AddCircle",
            doc: "Draws a circle of `radius` round `center` on the sketch and returns its SketchProfile.",
            params: &[("center", "Vector2"), ("radius", "number")],
            returns: "SketchProfile",
        },
    ),
    (
        ClassName::Sketch,
        Function {
            name: "AddPolygon",
            doc: "Draws a regular polygon of `sides` (3 to 64), its corners `radius` from `center`, and returns its SketchProfile.",
            params: &[
                ("center", "Vector2"),
                ("radius", "number"),
                ("sides", "number"),
            ],
            returns: "SketchProfile",
        },
    ),
    (
        ClassName::Sketch,
        Function {
            name: "AddSlot",
            doc: "Draws a slot (a rectangle with round ends) `length` end to end and `width` across, along the sketch's X through `center` (set the profile's Rotation to turn it), and returns its SketchProfile.",
            params: &[
                ("center", "Vector2"),
                ("length", "number"),
                ("width", "number"),
            ],
            returns: "SketchProfile",
        },
    ),
    (
        ClassName::Sketch,
        Function {
            name: "AddPath",
            doc: "Draws a closed path through `corners` (at least three), straight from one to the next and back to the first, and returns its SketchProfile with a SketchPoint for each corner. Set a point's TangentMode to Auto or Free to curve it.",
            params: &[("corners", "{Vector2}")],
            returns: "SketchProfile",
        },
    ),
    (
        ClassName::Sketch,
        Function {
            name: "Extrude",
            doc: "Adds an Extrude that pushes every closed shape of the sketch `distance` units off its plane (below it when negative), and returns it. Set its Direction, Taper, Material and Color as for any Extrude.",
            params: &[("distance", "number")],
            returns: "Extrude",
        },
    ),
    (
        ClassName::Sketch,
        Function {
            name: "AddHole",
            doc: "Adds a SketchHole at `position` on the sketch, `diameter` wide, drilled `depth` units down into the sketch solids under its plane, and returns it. Set its HoleType to Counterbore or Countersink for a wider head.",
            params: &[
                ("position", "Vector2"),
                ("diameter", "number"),
                ("depth", "number"),
            ],
            returns: "SketchHole",
        },
    ),
    (
        ClassName::Sketch,
        Function {
            name: "AddMoulding",
            doc: "Draws one of the built-in moulding profiles as a Path SketchProfile, its points editable, `offset` from the sketch's origin (none if left out), and returns it: HandrailRound, HandrailOgee, Baseboard, Crown, Cornice, Fascia, Gutter, StringCourse or Plinth. Each is drawn as a Sweep carries it: X out from the wall or post it runs along, Y up from the path.",
            params: &[("name", "string"), ("offset", "Vector2?")],
            returns: "SketchProfile",
        },
    ),
    (
        ClassName::Sketch,
        Function {
            name: "Sweep",
            doc: "Adds a Sweep that carries every outermost shape of the sketch along `path` (a Spline), and returns it. The sketch's X is the path's right and its Y is up. Set its Joins, Flip, Material and Color as for any Sweep.",
            params: &[("path", "Spline")],
            returns: "Sweep",
        },
    ),
    (
        ClassName::Sketch,
        Function {
            name: "Revolve",
            doc: "Adds a Revolve that turns the sketch's shapes `angle` degrees (360 if left out) round its `axis`, \"X\" or \"Y\" (\"Y\" if left out), through its origin, and returns it.",
            params: &[("axis", "string?"), ("angle", "number?")],
            returns: "Revolve",
        },
    ),
    (
        ClassName::Sketch,
        Function {
            name: "Loft",
            doc: "Adds a Loft that makes a solid from this sketch's biggest shape to `to`'s (another Sketch), and returns it.",
            params: &[("to", "Sketch")],
            returns: "Loft",
        },
    ),
    (
        ClassName::Sketch,
        Function {
            name: "ToWorld",
            doc: "Where `point` on the sketch is in the world, `up` units off its plane (0 if left out).",
            params: &[("point", "Vector2"), ("up", "number?")],
            returns: "Vector3",
        },
    ),
    (
        ClassName::Sketch,
        Function {
            name: "ToPlane",
            doc: "Where `position` in the world is on the sketch, however far off its plane.",
            params: &[("position", "Vector3")],
            returns: "Vector2",
        },
    ),
    (
        ClassName::NavigationAgent,
        Function {
            name: "Patrol",
            doc: "Sets PatrolSpline: the agent walks `spline`'s points in order from now on (nil stops).",
            params: &[("spline", "Spline?")],
            returns: "()",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "GetHeightAt",
            doc: "The ground's height (world Y) under `position`'s X and Z, blended between samples as it's drawn and collided with. nil off the terrain or over a hole.",
            params: &[("position", "Vector3")],
            returns: "number?",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "GetNormalAt",
            doc: "The way the ground faces under `position`'s X and Z: one unit long, pointing up out of it. nil off the terrain or over a hole.",
            params: &[("position", "Vector3")],
            returns: "Vector3?",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "GetSlopeAt",
            doc: "How steep the ground is under `position`'s X and Z, in degrees: 0 is flat, 90 a wall. The same slope TerrainLayer, Biome and ScatterRule conditions read. nil off the terrain or over a hole.",
            params: &[("position", "Vector3")],
            returns: "number?",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "IsHoleAt",
            doc: "Whether the ground under `position`'s X and Z is cut out (the Terrain Studio's Holes tool). False off the terrain.",
            params: &[("position", "Vector3")],
            returns: "boolean",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "GetMaterialAt",
            doc: "The TerrainLayer covering the most of the ground at the sample nearest `position`'s X and Z, painted or placed by its automatic rule: such as a footstep sound's material. nil off the terrain or with no TerrainLayer.",
            params: &[("position", "Vector3")],
            returns: "TerrainLayer?",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "GetMaterialWeightsAt",
            doc: "How much of each TerrainLayer covers the ground at the sample nearest `position`'s X and Z, from 0 to 1 and adding up to 1, keyed by the layer. Layers with none there are left out; empty off the terrain.",
            params: &[("position", "Vector3")],
            returns: "{ [TerrainLayer]: number }",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "GetBiomeAt",
            doc: "The Biome covering the most of the ground at the sample nearest `position`'s X and Z. nil off the terrain, or where no Biome is.",
            params: &[("position", "Vector3")],
            returns: "Biome?",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "GetWaterLevelAt",
            doc: "The world Y of the water's surface at rest over the ground under `position`'s X and Z: water painted there, or the Terrain's own Water where the ground is below WaterLevel, whichever is higher. nil where there's no water (or off the terrain). Waves rise and fall up to WaveHeight about it.",
            params: &[("position", "Vector3")],
            returns: "number?",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "IsUnderwater",
            doc: "Whether `position` is below the water's surface at rest there (GetWaterLevelAt), such as for a swimming check.",
            params: &[("position", "Vector3")],
            returns: "boolean",
        },
    ),
    (
        ClassName::Climate,
        Function {
            name: "ApplyBiome",
            doc: "Sets this Climate's Biome to a preset (see GetBiomeNames; case and spaces don't matter) and rewrites its ClimateSeasons with the preset's values, in its LengthUnit.",
            params: &[("name", "string")],
            returns: "()",
        },
    ),
    (
        ClassName::Climate,
        Function {
            name: "GetBiomeNames",
            doc: "The names ApplyBiome takes: TemperateForest, Boreal, Alpine and Arid.",
            params: &[],
            returns: "{ string }",
        },
    ),
    (
        ClassName::Climate,
        Function {
            name: "GetTemperatureAt",
            doc: "The air temperature in degrees Celsius at `position` (its height: LapseRate degrees colder per 100 studs up; nil for height 0) at game day `day` (nil for now), from the same seeded model the climate runs, storms and fronts included.",
            params: &[("position", "Vector3?"), ("day", "number?")],
            returns: "number",
        },
    ),
    (
        ClassName::Climate,
        Function {
            name: "GetSeasonAt",
            doc: "The season at game day `day` (nil for now), and how far through it, from 0 to 1.",
            params: &[("day", "number?")],
            returns: "(EnumItem, number)",
        },
    ),
    (
        ClassName::Climate,
        Function {
            name: "GetForecast",
            doc: "What the next `days` game days (7 if nil, up to 366) will bring, from today's start, worked out from the same Seed the climate runs, so it comes true: a table a day with Day, Season, Low and High (degrees Celsius), Precipitation (Enum.Precipitation: None, Rain, Sleet or Snow), StormHours and Intensity (the strongest storm's peak, 0 to 1).",
            params: &[("days", "number?")],
            returns: "{ { Day: number, Season: EnumItem, Low: number, High: number, Precipitation: EnumItem, StormHours: number, Intensity: number } }",
        },
    ),
    (
        ClassName::Climate,
        Function {
            name: "GetGroundAt",
            doc: "What lies on the ground at game day `day` (nil for now), worked out from the same Seed the climate runs: SnowDepth (studs in the open), CanopySnowDepth (studs under a whole canopy of crowns, which gets less snow but keeps it longer), Wetness (0 to 1: rain and meltwater wet the ground; it dries when nothing falls, faster warm and sunny), and the leaves' year: LeafColor (how far deciduous leaves have turned), LeafFall (the share fallen) and LeafLitter (how thickly fallen leaves lie), each 0 to 1.",
            params: &[("day", "number?")],
            returns: "{ SnowDepth: number, CanopySnowDepth: number, Wetness: number, LeafColor: number, LeafFall: number, LeafLitter: number }",
        },
    ),
    (
        ClassName::Climate,
        Function {
            name: "GetDate",
            doc: "The calendar date and clock at game day `day` (nil for now): Year, Season (Enum.Season), DayOfSeason and DayOfYear (each from 1), Hour and Minute (whole numbers), ClockTime (hours, with the fraction) and Text, such as \"Spring 3, Year 1, 06:30\", ready to show players.",
            params: &[("day", "number?")],
            returns: "{ Year: number, Season: EnumItem, DayOfSeason: number, DayOfYear: number, Hour: number, Minute: number, ClockTime: number, Text: string }",
        },
    ),
    (
        ClassName::Climate,
        Function {
            name: "GetSunTimes",
            doc: "When the sun rises and sets at game day `day` (nil for today), as clock hours, and how many hours it's up. With SeasonalDaylight, summer days are longer and winter days shorter, by Lighting's GeographicLatitude.",
            params: &[("day", "number?")],
            returns: "(number, number, number)",
        },
    ),
    (
        ClassName::Climate,
        Function {
            name: "SetTime",
            doc: "Moves the clock to `hour` (0 to 24, such as 18.5 for half past six in the evening) on the same day, by setting Day. To change the day too, set Day: whole days since the first spring, plus the hour as a fraction.",
            params: &[("hour", "number")],
            returns: "()",
        },
    ),
    (
        ClassName::Climate,
        Function {
            name: "GetTimeSignal",
            doc: "A signal that fires each day when the clock passes `hour` (0 to 24, to the minute), with the hour. Not when a script jumps Day more than a day, and not while the clock stands still.",
            params: &[("hour", "number")],
            returns: "Signal",
        },
    ),
    (
        ClassName::Climate,
        Function {
            name: "AtTime",
            doc: "Calls `handler` each day when the clock passes `hour` (0 to 24, such as 18 for six in the evening), with the hour, and returns the connection: call its Disconnect to stop. The same as GetTimeSignal(hour):Connect(handler).",
            params: &[("hour", "number"), ("handler", "(hour: number) -> ()")],
            returns: "Connection",
        },
    ),
    (
        ClassName::Weather,
        Function {
            name: "ApplyPreset",
            doc: "Sets this Weather to one of the Weather inspector's one-click presets (see GetPresetNames), easing in over the preset's own time or `seconds`, and the World's GlobalWind to its wind. For the sky and weather together, use Lighting:TransitionToPreset; while one runs it keeps setting the Weather.",
            params: &[("name", "string"), ("seconds", "number?")],
            returns: "()",
        },
    ),
    (
        ClassName::Weather,
        Function {
            name: "GetPresetNames",
            doc: "The names ApplyPreset takes: Clear, Drizzle, Rain, Storm, Light Snow, Heavy Snow, Blizzard and Wet After Rain.",
            params: &[],
            returns: "{ string }",
        },
    ),
    (
        ClassName::Weather,
        Function {
            name: "GetWeatherAt",
            doc: "How wet and snowy it is at `position`, where this Weather is heading, with the WeatherVolumes there blended in as surfaces show them: Wetness and Snow (0 to 1), SnowThickness (units), Rain and Snowfall (0 to 1, none where a WeatherVolume keeps them off) and Sheltered. Roofs and painted Interior cells aren't counted (they're found from what's drawn): mark a shelter with a WeatherVolume to know it here.",
            params: &[("position", "Vector3")],
            returns: "{ Wetness: number, Snow: number, SnowThickness: number, Rain: number, Snowfall: number, Sheltered: boolean }",
        },
    ),
    (
        ClassName::WaterVolume,
        Function {
            name: "ApplyWaterPreset",
            doc: "Gives this water one of the editor's water presets (see GetWaterPresetNames): its WaterColor, WaterClarity, WaveHeight, WaveLength, WaveSpeed and WaveVariation, its SwellHeight and SwellLength with a SwellDirection turned from its WaveDirection (the seas have a swell; a lake and a river none), and a WaterCurrent along its WaveDirection (a River flows; the rest are still). The name ignores case and spaces.",
            params: &[("name", "string")],
            returns: "()",
        },
    ),
    (
        ClassName::WaterVolume,
        Function {
            name: "GetWaterPresetNames",
            doc: "The names ApplyWaterPreset takes: Calm Lake, Sheltered Harbor, River, Coastal Sea, Northern Sea, Open Ocean, Stormy Ocean and Pond.",
            params: &[],
            returns: "{ string }",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "ApplyWaterPreset",
            doc: "Gives this Terrain's water (its flood and painted water) one of the editor's water presets (see GetWaterPresetNames): its WaterColor, WaterClarity, WaveHeight, WaveLength, WaveSpeed and WaveVariation, its SwellHeight and SwellLength with a SwellDirection turned from its WaveDirection (the seas have a swell; a lake and a river none), and a WaterCurrent along its WaveDirection (a River flows; the rest are still). The name ignores case and spaces.",
            params: &[("name", "string")],
            returns: "()",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "GetWaterPresetNames",
            doc: "The names ApplyWaterPreset takes: Calm Lake, Sheltered Harbor, River, Coastal Sea, Northern Sea, Open Ocean, Stormy Ocean and Pond.",
            params: &[],
            returns: "{ string }",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "Raise",
            doc: "Raises the ground round `position` (its X and Z) by `units` at the middle, fading out to `radius` units away: one stamp of the Terrain Studio's Raise brush. A negative `units` lowers it. Edits from server Scripts reach every player; a ClientScript's stay on its device.",
            params: &[
                ("position", "Vector3"),
                ("radius", "number"),
                ("units", "number"),
            ],
            returns: "()",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "Lower",
            doc: "Lowers the ground round `position` by `units` at the middle, fading out to `radius` units away (the Terrain Studio's Lower brush).",
            params: &[
                ("position", "Vector3"),
                ("radius", "number"),
                ("units", "number"),
            ],
            returns: "()",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "Smooth",
            doc: "Evens out bumps within `radius` units of `position`; `amount` from 0 to 1 (default 0.5) is how far, as the Terrain Studio's Smooth brush.",
            params: &[
                ("position", "Vector3"),
                ("radius", "number"),
                ("amount", "number?"),
            ],
            returns: "()",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "Flatten",
            doc: "Moves the ground within `radius` units of `position` toward world Y `height` (default `position`'s Y), all the way at the middle with `amount` 1 (the default), fading out to the edge.",
            params: &[
                ("position", "Vector3"),
                ("radius", "number"),
                ("height", "number?"),
                ("amount", "number?"),
            ],
            returns: "()",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "PaintMaterial",
            doc: "Paints TerrainLayer `layer` (the Instance or its name, one of the Terrain's first eight) within `radius` units of `position`; `amount` from 0 to 1 (default 1) is how much at the middle.",
            params: &[
                ("position", "Vector3"),
                ("radius", "number"),
                ("layer", "TerrainLayer | string"),
                ("amount", "number?"),
            ],
            returns: "()",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "ErasePaint",
            doc: "Takes paint away within `radius` units of `position`, back to the TerrainLayers' and Biomes' automatic rules.",
            params: &[("position", "Vector3"), ("radius", "number")],
            returns: "()",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "CutHole",
            doc: "Cuts the ground out within `radius` units of `position`, for a cave mouth or a pit: nothing is drawn or collided with there.",
            params: &[("position", "Vector3"), ("radius", "number")],
            returns: "()",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "FillHole",
            doc: "Fills holes back in within `radius` units of `position`.",
            params: &[("position", "Vector3"), ("radius", "number")],
            returns: "()",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "SetWater",
            doc: "Fills water to world Y `level` (default `position`'s Y) within `radius` units of `position`, as the Terrain Studio's Water brush paints it.",
            params: &[
                ("position", "Vector3"),
                ("radius", "number"),
                ("level", "number?"),
            ],
            returns: "()",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "RemoveWater",
            doc: "Takes painted water away within `radius` units of `position`. The Terrain's own Water (below WaterLevel) is a property.",
            params: &[("position", "Vector3"), ("radius", "number")],
            returns: "()",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "AddFoliage",
            doc: "Places one plant, prop or model on the ground under `position`: `source` is \"plant:<name>\", \"prop:<name>\" or a model's path, as in a ScatterRule's Models. `options` may set Yaw (degrees), Scale, CanCollide, Lean (0 to 1, toward the slope), Sink (units) and CastShadow.",
            params: &[
                ("source", "string"),
                ("position", "Vector3"),
                (
                    "options",
                    "{ Yaw: number?, Scale: number?, CanCollide: boolean?, Lean: number?, Sink: number?, CastShadow: boolean? }?",
                ),
            ],
            returns: "()",
        },
    ),
    (
        ClassName::Terrain,
        Function {
            name: "RemoveFoliage",
            doc: "Removes the painted plants, props and models within `radius` units of `position` (not what ScatterRules place) and returns how many.",
            params: &[("position", "Vector3"), ("radius", "number")],
            returns: "number",
        },
    ),
    (
        ClassName::TerrainPath,
        Function {
            name: "Apply",
            doc: "Applies this TerrainPath to every Terrain in the World, as its Apply to Terrain button does: flattens the ground along its Spline, paints its Layer and ShoulderLayer and clears scatter. Returns whether anything changed. Edits from server Scripts reach every player.",
            params: &[],
            returns: "boolean",
        },
    ),
    (
        ClassName::AnimationTrack,
        Function {
            name: "Play",
            doc: "Plays the clip from its start, fading in over `fadeTime` seconds (0.1 if left out) to `weight` (1), at `speed` (1). Where it and what plays under it animate the same thing, the track started last wins.",
            params: &[
                ("fadeTime?", "number"),
                ("weight?", "number"),
                ("speed?", "number"),
            ],
            returns: "()",
        },
    ),
    (
        ClassName::AnimationTrack,
        Function {
            name: "Stop",
            doc: "Stops it, fading out over `fadeTime` seconds (0.1 if left out). Stopped fires once it has faded out.",
            params: &[("fadeTime?", "number")],
            returns: "()",
        },
    ),
    (
        ClassName::AnimationTrack,
        Function {
            name: "AdjustSpeed",
            doc: "Plays it this many times as fast from now (1 is normal, 0 holds, negative plays backwards).",
            params: &[("speed?", "number")],
            returns: "()",
        },
    ),
    (
        ClassName::AnimationTrack,
        Function {
            name: "AdjustWeight",
            doc: "Fades how much it counts to `weight` (0 to 1) over `fadeTime` seconds (0.1 if left out).",
            params: &[("weight?", "number"), ("fadeTime?", "number")],
            returns: "()",
        },
    ),
    (
        ClassName::AnimationTrack,
        Function {
            name: "GetMarkerReachedSignal",
            doc: "An event that fires each time the track passes the clip's event named `name`. The handler gets the name.",
            params: &[("name", "string")],
            returns: "Signal",
        },
    ),
    (
        ClassName::Animation,
        Function {
            name: "Play",
            doc: "Removed (an error that names the fix): `animator:LoadAnimation(animation)` gives an AnimationTrack to play, stop and pause instead.",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::Animation,
        Function {
            name: "Stop",
            doc: "Removed (an error that names the fix): `animator:LoadAnimation(animation)` gives an AnimationTrack to play, stop and pause instead.",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::Animation,
        Function {
            name: "Pause",
            doc: "Removed (an error that names the fix): `animator:LoadAnimation(animation)` gives an AnimationTrack to play, stop and pause instead.",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::Animation,
        Function {
            name: "Resume",
            doc: "Removed (an error that names the fix): `animator:LoadAnimation(animation)` gives an AnimationTrack to play, stop and pause instead.",
            params: &[],
            returns: "()",
        },
    ),
    (
        ClassName::ParticleEmitter,
        Function {
            name: "Emit",
            doc: "Gives off this many particles at once (up to 1000), even while Enabled is false, such as a burst of sparks when something breaks.",
            params: &[("count", "number")],
            returns: "()",
        },
    ),
    (
        ClassName::Sound,
        Function {
            name: "Resume",
            doc: "Carries on playing a paused sound, or plays a stopped one from the start (sets Playing to true).",
            params: &[],
            returns: "()",
        },
    ),
];

/// Fields only some classes have, besides their properties and events.
pub(super) const CLASS_FIELDS: &[(ClassName, Field)] = &[
    (
        ClassName::TextChatService,
        Field {
            name: "OnIncomingMessage",
            ty: "(message: { Text: string, Player: Player? }) -> string?",
            doc: "Scripts only (Phase 67): sees each message a player sends before anyone else does, and returns the text to send (changed or not), or nil to drop it: `ChatService.OnIncomingMessage = function(message) return message.Text end`. It must return at once; an error keeps the message as it was.",
        },
    ),
    (
        ClassName::RemoteFunction,
        Field {
            name: "OnServerInvoke",
            ty: "(Player, ...any) -> ...any",
            doc: "The function that answers `InvokeServer`: `remote.OnServerInvoke = function(player, ...) return ... end`. Setting it replaces the one before; it can be set, not read. Questions asked before it's set wait for it.",
        },
    ),
    (
        ClassName::RemoteFunction,
        Field {
            name: "OnClientInvoke",
            ty: "(...any) -> ...any",
            doc: "The function that answers a Script's `InvokeClient`: `remote.OnClientInvoke = function(...) return ... end`. Setting it replaces the one before; it can be set, not read. Questions asked before it's set wait for it.",
        },
    ),
    (
        ClassName::BindableFunction,
        Field {
            name: "OnInvoke",
            ty: "(...any) -> ...any",
            doc: "The function `Invoke` calls: `func.OnInvoke = function(...) return ... end`. Setting it replaces the one before; it can be set, not read. Each side has its own.",
        },
    ),
    (
        ClassName::DataModel,
        Field {
            name: "Cleanup",
            ty: "Cleanup",
            doc: "Destroys Instances later (same as `game:GetService(\"Cleanup\")`).",
        },
    ),
    (
        ClassName::DataModel,
        Field {
            name: "HttpService",
            ty: "HttpService",
            doc: "JSON and GUIDs (same as `game:GetService(\"HttpService\")`).",
        },
    ),
    (
        ClassName::DataModel,
        Field {
            name: "ContentProvider",
            ty: "ContentProvider",
            doc: "Loads files ahead of time (same as `game:GetService(\"ContentProvider\")`).",
        },
    ),
    (
        ClassName::DataModel,
        Field {
            name: "DataService",
            ty: "DataService",
            doc: "The project's data tables (same as `game:GetService(\"DataService\")`).",
        },
    ),
    (
        ClassName::Camera,
        Field {
            name: "Transform",
            ty: "Transform",
            doc: "Its Position and Orientation as one Transform. `world.CurrentCamera.Transform = viewpoint.Transform` cuts to a viewpoint once; `world.CurrentCamera = viewpoint` keeps looking through it. TweenService moves either smoothly.",
        },
    ),
    (
        ClassName::Camera,
        Field {
            name: "LookVector",
            ty: "Vector3",
            doc: "`CurrentCamera` only: the direction it looks in, one unit long. Read-only.",
        },
    ),
    (
        ClassName::Camera,
        Field {
            name: "CameraType",
            ty: "EnumCameraType",
            doc: "`CurrentCamera` only: who moves it. `Custom` (the default) is the character controller's camera, or the fly camera; `Scriptable` leaves Transform entirely to scripts; `Follow` and `Track` follow CameraSubject from where the camera was (Follow turning as the subject turns, Track not); `Fixed` stays put. Back to Custom, the controller has it again.",
        },
    ),
    (
        ClassName::Camera,
        Field {
            name: "CameraSubject",
            ty: "Instance?",
            doc: "`CurrentCamera` only: what Follow and Track follow: a Model, a part, or a character controller or agent (its body). Nil follows nothing.",
        },
    ),
    (
        ClassName::Camera,
        Field {
            name: "Focus",
            ty: "Transform",
            doc: "`CurrentCamera` only: what it's looking at: what a script set, otherwise CameraSubject, otherwise 10 units in front of it.",
        },
    ),
    (
        ClassName::Camera,
        Field {
            name: "ViewportSize",
            ty: "Vector2",
            doc: "`CurrentCamera` only: the view's size in pixels (the window, or the editor's viewport). Read-only.",
        },
    ),
    (
        ClassName::Camera,
        Field {
            name: "Viewpoint",
            ty: "Camera?",
            doc: "`CurrentCamera` only: the Camera object it looks through, or nil. Set it (or `world.CurrentCamera = viewpoint`) to switch to a placed Camera: the view takes its Transform and FieldOfView every frame, so tweening or keying the Camera moves the view. Nil, or setting CameraType, gives the camera back.",
        },
    ),
    (
        ClassName::Attachment,
        Field {
            name: "Transform",
            ty: "Transform",
            doc: "Its Position and Orientation on its part as one Transform. Setting it sets both.",
        },
    ),
    (
        ClassName::Attachment,
        Field {
            name: "WorldTransform",
            ty: "Transform",
            doc: "Where it is in the world: its part's Transform times its own. Setting it moves it on its part.",
        },
    ),
    (
        ClassName::Attachment,
        Field {
            name: "WorldPosition",
            ty: "Vector3",
            doc: "Where it is in the world. Setting it moves it on its part.",
        },
    ),
    (
        ClassName::Attachment,
        Field {
            name: "WorldOrientation",
            ty: "Vector3",
            doc: "How it's turned in the world, in degrees. Setting it turns it on its part.",
        },
    ),
    (
        ClassName::Attachment,
        Field {
            name: "Axis",
            ty: "Vector3",
            doc: "The way its X points, relative to its part. Setting it turns the attachment, keeping SecondaryAxis as close as it can.",
        },
    ),
    (
        ClassName::Attachment,
        Field {
            name: "SecondaryAxis",
            ty: "Vector3",
            doc: "The way its Y points, relative to its part. Setting it turns the attachment around its Axis.",
        },
    ),
    (
        ClassName::Attachment,
        Field {
            name: "WorldAxis",
            ty: "Vector3",
            doc: "The way its X points in the world. Read-only.",
        },
    ),
    (
        ClassName::Attachment,
        Field {
            name: "WorldSecondaryAxis",
            ty: "Vector3",
            doc: "The way its Y points in the world. Read-only.",
        },
    ),
    (
        ClassName::Part,
        Field {
            name: "Transform",
            ty: "Transform",
            doc: PART_CFRAME_DOC,
        },
    ),
    (
        ClassName::MeshPart,
        Field {
            name: "Transform",
            ty: "Transform",
            doc: PART_CFRAME_DOC,
        },
    ),
    (
        ClassName::Part,
        Field {
            name: "AssemblyMass",
            ty: "number",
            doc: ASSEMBLY_MASS_DOC,
        },
    ),
    (
        ClassName::Part,
        Field {
            name: "AssemblyCenterOfMass",
            ty: "Vector3",
            doc: CENTER_OF_MASS_DOC,
        },
    ),
    (
        ClassName::Part,
        Field {
            name: "AssemblyLinearMomentum",
            ty: "Vector3",
            doc: LINEAR_MOMENTUM_DOC,
        },
    ),
    (
        ClassName::Part,
        Field {
            name: "CurrentPhysicalProperties",
            ty: "PhysicalProperties",
            doc: CURRENT_PHYSICAL_DOC,
        },
    ),
    (
        ClassName::MeshPart,
        Field {
            name: "AssemblyMass",
            ty: "number",
            doc: ASSEMBLY_MASS_DOC,
        },
    ),
    (
        ClassName::MeshPart,
        Field {
            name: "AssemblyCenterOfMass",
            ty: "Vector3",
            doc: CENTER_OF_MASS_DOC,
        },
    ),
    (
        ClassName::MeshPart,
        Field {
            name: "AssemblyLinearMomentum",
            ty: "Vector3",
            doc: LINEAR_MOMENTUM_DOC,
        },
    ),
    (
        ClassName::MeshPart,
        Field {
            name: "CurrentPhysicalProperties",
            ty: "PhysicalProperties",
            doc: CURRENT_PHYSICAL_DOC,
        },
    ),
    (
        ClassName::DataModel,
        Field {
            name: "InputService",
            ty: "InputService",
            doc: "The player's keyboard, mouse and controllers (same as `game:GetService(\"InputService\")`).",
        },
    ),
    (
        ClassName::DataModel,
        Field {
            name: "ActionService",
            ty: "ActionService",
            doc: "Functions bound to inputs by priority (same as `game:GetService(\"ActionService\")`).",
        },
    ),
    (
        ClassName::DataModel,
        Field {
            name: "RunService",
            ty: "RunService",
            doc: "The game's frame loop, with `BeforePhysics`, `Update` and `BeforeRender` (same as `game:GetService(\"RunService\")`).",
        },
    ),
    (
        ClassName::DataModel,
        Field {
            name: "TweenService",
            ty: "TweenService",
            doc: "Moves properties smoothly to goals (same as `game:GetService(\"TweenService\")`).",
        },
    ),
    (
        ClassName::DataModel,
        Field {
            name: "TagService",
            ty: "TagService",
            doc: "Tags on Instances (same as `game:GetService(\"TagService\")`).",
        },
    ),
    (
        ClassName::DataModel,
        Field {
            name: "SaveService",
            ty: "SaveService",
            doc: "Save slots, player data, settings and checkpoints (same as `game:GetService(\"SaveService\")`).",
        },
    ),
    (
        ClassName::DataModel,
        Field {
            name: "LevelService",
            ty: "LevelService",
            doc: "The game's levels (same as `game:GetService(\"LevelService\")`).",
        },
    ),
    (
        ClassName::DataModel,
        Field {
            name: "PhysicsService",
            ty: "PhysicsService",
            doc: "Collision groups (same as `game:GetService(\"PhysicsService\")`).",
        },
    ),
    (
        ClassName::DataModel,
        Field {
            name: "ConsoleService",
            ty: "ConsoleService",
            doc: "The game's Game Console commands (same as `game:GetService(\"ConsoleService\")`).",
        },
    ),
    (
        ClassName::DataModel,
        Field {
            name: "NetworkService",
            ty: "NetworkService",
            doc: "Hosting and joining games (same as `game:GetService(\"NetworkService\")`).",
        },
    ),
    (
        ClassName::DataModel,
        Field {
            name: "ReplayService",
            ty: "ReplayService",
            doc: "Replays and kill cams (same as `game:GetService(\"ReplayService\")`).",
        },
    ),
    (
        ClassName::DataModel,
        Field {
            name: "ShieldService",
            ty: "ShieldService",
            doc: "The game's side of Axcenity Shield, in Scripts only (same as `game:GetService(\"ShieldService\")`).",
        },
    ),
    (
        ClassName::DataModel,
        Field {
            name: "LocalizationService",
            ty: "LocalizationService",
            doc: "The language UI text shows (same as `game:GetService(\"LocalizationService\")`).",
        },
    ),
    (
        ClassName::DataModel,
        Field {
            name: "GuiService",
            ty: "GuiService",
            doc: "The player's game UI settings (same as `game:GetService(\"GuiService\")`).",
        },
    ),
    (
        ClassName::DataModel,
        Field {
            name: "UserGameSettings",
            ty: "UserGameSettings",
            doc: "This computer's graphics settings (same as `game:GetService(\"UserGameSettings\")`).",
        },
    ),
    (
        ClassName::DataModel,
        Field {
            name: "XRService",
            ty: "XRService",
            doc: "A game played in a VR headset: the player's head and hands, how they move, a controller's buzz (same as `game:GetService(\"XRService\")`). ClientScripts only.",
        },
    ),
    (
        ClassName::DataModel,
        Field {
            name: "LoadFirst",
            ty: "LoadFirst",
            doc: "What loads first on the player's side, with `RemoveDefaultLoadingScreen` (same as `game:GetService(\"LoadFirst\")`).",
        },
    ),
    (
        ClassName::Workspace,
        Field {
            name: "CurrentCamera",
            ty: "Camera",
            doc: "The camera the player sees through. Set it to a Camera object to look through that Camera (its `Viewpoint`), and to nil to go back to the player's own camera.",
        },
    ),
    (
        ClassName::Workspace,
        Field {
            name: "DistributedGameTime",
            ty: "number",
            doc: "Seconds of game time elapsed since the session started. Read-only.",
        },
    ),
    (
        ClassName::Players,
        Field {
            name: "LocalPlayer",
            ty: "Player",
            doc: "The player on this device.",
        },
    ),
    (
        ClassName::Animator,
        Field {
            name: "CurrentState",
            ty: "string",
            doc: "The name of the state playing (read-only; use `Play` to change it). Empty until the animator first runs.",
        },
    ),
    (
        ClassName::Humanoid,
        Field {
            name: "WalkSpeed",
            ty: "number",
            doc: "Its controller's WalkSpeed.",
        },
    ),
    (
        ClassName::Humanoid,
        Field {
            name: "RunSpeed",
            ty: "number",
            doc: "Its controller's RunSpeed.",
        },
    ),
    (
        ClassName::Humanoid,
        Field {
            name: "JumpHeight",
            ty: "number",
            doc: "Its controller's JumpHeight.",
        },
    ),
    (
        ClassName::Humanoid,
        Field {
            name: "Sit",
            ty: "boolean",
            doc: "Its controller's Sit.",
        },
    ),
    (
        ClassName::Humanoid,
        Field {
            name: "PlatformStand",
            ty: "boolean",
            doc: "Its controller's PlatformStand.",
        },
    ),
    (
        ClassName::Humanoid,
        Field {
            name: "AutoRotate",
            ty: "boolean",
            doc: "Its controller's AutoRotate.",
        },
    ),
    (
        ClassName::Humanoid,
        Field {
            name: "MoveDirection",
            ty: "Vector3",
            doc: "Its controller's MoveDirection.",
        },
    ),
    (
        ClassName::Humanoid,
        Field {
            name: "Health",
            ty: "number",
            doc: "Its Health's Health; setting it fires HealthChanged (and Died at 0).",
        },
    ),
    (
        ClassName::Humanoid,
        Field {
            name: "MaxHealth",
            ty: "number",
            doc: "Its Health's MaxHealth.",
        },
    ),
    (
        ClassName::Humanoid,
        Field {
            name: "DisplayName",
            ty: "string",
            doc: "Its Health's DisplayName.",
        },
    ),
    (
        ClassName::Humanoid,
        Field {
            name: "HealthDisplayDistance",
            ty: "number",
            doc: "Its Health's HealthDisplayDistance.",
        },
    ),
    (
        ClassName::Sequence,
        Field {
            name: "TimePosition",
            ty: "number",
            doc: "Seconds from its start. Set it to jump there (the events between aren't fired).",
        },
    ),
    (
        ClassName::Sequence,
        Field {
            name: "IsPlaying",
            ty: "boolean",
            doc: "True from Play until it's paused, stopped or ends (read-only).",
        },
    ),
    (
        ClassName::Sequence,
        Field {
            name: "Length",
            ty: "number",
            doc: "Its file's duration in seconds (read-only; 0 if the file can't be read).",
        },
    ),
    (
        ClassName::Spline,
        Field {
            name: "Length",
            ty: "number",
            doc: "How long its curve is, in units (read-only; 0 with fewer than two points).",
        },
    ),
    (
        ClassName::AnimationTrack,
        Field {
            name: "IsPlaying",
            ty: "boolean",
            doc: "True from Play until Stop, or until a clip that doesn't loop ends (read-only).",
        },
    ),
    (
        ClassName::AnimationTrack,
        Field {
            name: "Length",
            ty: "number",
            doc: "The clip's length in seconds (read-only; 0 until the clip has been read, a frame after LoadAnimation).",
        },
    ),
    (
        ClassName::AnimationTrack,
        Field {
            name: "Looped",
            ty: "boolean",
            doc: "Whether it plays again from the start when it ends. Starts as the clip's own.",
        },
    ),
    (
        ClassName::AnimationTrack,
        Field {
            name: "Speed",
            ty: "number",
            doc: "How fast it plays (read-only; use AdjustSpeed).",
        },
    ),
    (
        ClassName::AnimationTrack,
        Field {
            name: "TimePosition",
            ty: "number",
            doc: "Seconds into the clip. Set it to jump there.",
        },
    ),
    (
        ClassName::AnimationTrack,
        Field {
            name: "WeightCurrent",
            ty: "number",
            doc: "How much it counts now, from 0 to 1, while fading (read-only).",
        },
    ),
    (
        ClassName::AnimationTrack,
        Field {
            name: "WeightTarget",
            ty: "number",
            doc: "The weight it's fading to (read-only; use AdjustWeight).",
        },
    ),
    (
        ClassName::AnimationTrack,
        Field {
            name: "LowerBodyWeight",
            ty: "number",
            doc: "How much it moves the hips and legs, from 0 to 1, times its weight. 1 (the default) moves the whole body; 0 moves only the spine and up, so the legs keep walking under a punch or a wave.",
        },
    ),
    (
        ClassName::AnimationTrack,
        Field {
            name: "Animation",
            ty: "Animation",
            doc: "The Animation it was loaded from (read-only).",
        },
    ),
    (
        ClassName::HingeConstraint,
        Field {
            name: "CurrentAngle",
            ty: "number",
            doc: "How far Attachment1 is turned from Attachment0 around the axis now, in degrees from -180 to 180 (read-only).",
        },
    ),
    (
        ClassName::CylindricalConstraint,
        Field {
            name: "CurrentAngle",
            ty: "number",
            doc: "How far Attachment1 is turned from Attachment0 around the axis now, in degrees from -180 to 180 (read-only).",
        },
    ),
    (
        ClassName::PrismaticConstraint,
        Field {
            name: "CurrentPosition",
            ty: "number",
            doc: "How far Attachment1 is from Attachment0 along the axis now, in units (read-only).",
        },
    ),
    (
        ClassName::CylindricalConstraint,
        Field {
            name: "CurrentPosition",
            ty: "number",
            doc: "How far Attachment1 is from Attachment0 along the axis now, in units (read-only).",
        },
    ),
    (
        ClassName::SpringConstraint,
        Field {
            name: "CurrentLength",
            ty: "number",
            doc: "How far apart the attachments are now, in units (read-only).",
        },
    ),
    (
        ClassName::RopeConstraint,
        Field {
            name: "CurrentLength",
            ty: "number",
            doc: "How far apart the attachments are now, in units (read-only).",
        },
    ),
    (
        ClassName::RodConstraint,
        Field {
            name: "CurrentLength",
            ty: "number",
            doc: "How far apart the attachments are now, in units (read-only).",
        },
    ),
];

pub(super) const LIBRARIES: &[Library] = &[
    Library {
        global: "Instance",
        doc: "Creates Instances.",
        constants: &[],
        functions: &[Function {
            name: "new",
            doc: "Creates an Instance of this class with default properties and no parent. Set `Parent` to put it in the world.",
            params: &[("className", "string")],
            returns: "Instance",
        }],
    },
    Library {
        global: "Vector3",
        doc: "Creates Vector3 values.",
        constants: &[
            Field {
                name: "zero",
                ty: "Vector3",
                doc: "(0, 0, 0).",
            },
            Field {
                name: "one",
                ty: "Vector3",
                doc: "(1, 1, 1).",
            },
            Field {
                name: "xAxis",
                ty: "Vector3",
                doc: "(1, 0, 0).",
            },
            Field {
                name: "yAxis",
                ty: "Vector3",
                doc: "(0, 1, 0): up.",
            },
            Field {
                name: "zAxis",
                ty: "Vector3",
                doc: "(0, 0, 1).",
            },
        ],
        functions: &[Function {
            name: "new",
            doc: "A new Vector3. Left-out components are 0.",
            params: &[("x?", "number"), ("y?", "number"), ("z?", "number")],
            returns: "Vector3",
        }],
    },
    Library {
        global: "Vector2",
        doc: "Creates Vector2 values.",
        constants: &[
            Field {
                name: "zero",
                ty: "Vector2",
                doc: "(0, 0).",
            },
            Field {
                name: "one",
                ty: "Vector2",
                doc: "(1, 1).",
            },
            Field {
                name: "xAxis",
                ty: "Vector2",
                doc: "(1, 0).",
            },
            Field {
                name: "yAxis",
                ty: "Vector2",
                doc: "(0, 1).",
            },
        ],
        functions: &[Function {
            name: "new",
            doc: "A new Vector2. Left-out components are 0.",
            params: &[("x?", "number"), ("y?", "number")],
            returns: "Vector2",
        }],
    },
    Library {
        global: "NumberSequence",
        doc: "Creates NumberSequences, such as a ParticleEmitter's `SizeOverLife`.",
        constants: &[],
        functions: &[Function {
            name: "new",
            doc: "The same number throughout (`NumberSequence.new(2)`), a start and an end (`NumberSequence.new(1, 0)`), or a list of 2 to 20 NumberSequenceKeypoints in time order from 0 to 1.",
            params: &[
                ("valueOrKeypoints", "number | { NumberSequenceKeypoint }"),
                ("endValue?", "number"),
            ],
            returns: "NumberSequence",
        }],
    },
    Library {
        global: "NumberSequenceKeypoint",
        doc: "Creates the points of a NumberSequence.",
        constants: &[],
        functions: &[Function {
            name: "new",
            doc: "A point at `time` (0 to 1) with `value`, give or take `envelope` (0 when left out).",
            params: &[
                ("time", "number"),
                ("value", "number"),
                ("envelope?", "number"),
            ],
            returns: "NumberSequenceKeypoint",
        }],
    },
    Library {
        global: "ColorSequence",
        doc: "Creates ColorSequences, such as a ParticleEmitter's `ColorOverLife`.",
        constants: &[],
        functions: &[Function {
            name: "new",
            doc: "The same color throughout, a start and an end color, or a list of 2 to 20 ColorSequenceKeypoints in time order from 0 to 1.",
            params: &[
                ("colorOrKeypoints", "Color | { ColorSequenceKeypoint }"),
                ("endColor?", "Color"),
            ],
            returns: "ColorSequence",
        }],
    },
    Library {
        global: "ColorSequenceKeypoint",
        doc: "Creates the points of a ColorSequence.",
        constants: &[],
        functions: &[Function {
            name: "new",
            doc: "A point at `time` (0 to 1) with `color`.",
            params: &[("time", "number"), ("color", "Color")],
            returns: "ColorSequenceKeypoint",
        }],
    },
    Library {
        global: "PhysicalProperties",
        doc: "Creates PhysicalProperties for `CustomPhysicalProperties`.",
        constants: &[],
        functions: &[Function {
            name: "new",
            doc: "A material's properties (`PhysicalProperties.new(Enum.Material.Ice)`), or your own: `PhysicalProperties.new(density, friction, elasticity, frictionWeight, elasticityWeight)`. The weights are 1 when left out; numbers out of range are brought into it.",
            params: &[
                ("densityOrMaterial", "number | EnumMaterial"),
                ("friction?", "number"),
                ("elasticity?", "number"),
                ("frictionWeight?", "number"),
                ("elasticityWeight?", "number"),
            ],
            returns: "PhysicalProperties",
        }],
    },
    Library {
        global: "Color",
        doc: "Creates Color values.",
        constants: &[],
        functions: &[
            Function {
                name: "new",
                doc: "A color from channels between 0 and 1. Left-out channels are 0.",
                params: &[("r?", "number"), ("g?", "number"), ("b?", "number")],
                returns: "Color",
            },
            Function {
                name: "fromRGB",
                doc: "A color from channels between 0 and 255, as in most paint programs.",
                params: &[("r?", "number"), ("g?", "number"), ("b?", "number")],
                returns: "Color",
            },
            Function {
                name: "fromHSV",
                doc: "A color from hue, saturation and value, each from 0 to 1. Hue goes round the color wheel from red (0) through green (1/3) and blue (2/3) back to red (1).",
                params: &[
                    ("hue", "number"),
                    ("saturation", "number"),
                    ("value", "number"),
                ],
                returns: "Color",
            },
            Function {
                name: "fromHex",
                doc: "A color from six hex digits such as `\"#ff8000\"` or three such as `\"#f80\"`, with or without the `#`.",
                params: &[("hex", "string")],
                returns: "Color",
            },
        ],
    },
    Library {
        global: "Transform",
        doc: "Creates Transform values.",
        constants: &[Field {
            name: "identity",
            ty: "Transform",
            doc: "At the origin with no turn.",
        }],
        functions: &[
            Function {
                name: "new",
                doc: "A Transform at a position with no turn: `Transform.new()`, `Transform.new(position)` or `Transform.new(x, y, z)`.",
                params: &[
                    ("x?", "number | Vector3"),
                    ("y?", "number"),
                    ("z?", "number"),
                ],
                returns: "Transform",
            },
            Function {
                name: "lookAt",
                doc: "A Transform at `at` whose front (LookVector) faces `target`, with its top as close to `up` (left out: straight up) as it can be.",
                params: &[("at", "Vector3"), ("target", "Vector3"), ("up?", "Vector3")],
                returns: "Transform",
            },
            Function {
                name: "Angles",
                doc: "A turn by these angles in radians around X, then Y, then Z, such as `Transform.Angles(0, math.rad(90), 0)`.",
                params: &[("rx?", "number"), ("ry?", "number"), ("rz?", "number")],
                returns: "Transform",
            },
            Function {
                name: "fromEulerAnglesYXZ",
                doc: "The turn an `Orientation` stands for, in radians: around Z, then X, then Y.",
                params: &[("rx?", "number"), ("ry?", "number"), ("rz?", "number")],
                returns: "Transform",
            },
            Function {
                name: "fromAxisAngle",
                doc: "A turn by `angle` radians around `axis`.",
                params: &[("axis", "Vector3"), ("angle", "number")],
                returns: "Transform",
            },
        ],
    },
    Library {
        global: "Random",
        doc: "Creates random number generators.",
        constants: &[],
        functions: &[Function {
            name: "new",
            doc: "A generator. The same `seed` gives the same numbers on every run and platform; left out, each generator is different.",
            params: &[("seed?", "number")],
            returns: "Random",
        }],
    },
    Library {
        global: "Span2",
        doc: "Creates UI positions and sizes.",
        constants: &[],
        functions: &[
            Function {
                name: "new",
                doc: "A UI value from scale and pixel offset on each axis. Left-out components are 0.",
                params: &[
                    ("xScale?", "number"),
                    ("xOffset?", "number"),
                    ("yScale?", "number"),
                    ("yOffset?", "number"),
                ],
                returns: "Span2",
            },
            Function {
                name: "fromScale",
                doc: "A UI value made from scale components, with no pixel offsets.",
                params: &[("x?", "number"), ("y?", "number")],
                returns: "Span2",
            },
            Function {
                name: "fromOffset",
                doc: "A UI value made from pixel offsets, with no scale components.",
                params: &[("x?", "number"), ("y?", "number")],
                returns: "Span2",
            },
        ],
    },
    Library {
        global: "TweenInfo",
        doc: "Creates TweenInfo values.",
        constants: &[],
        functions: &[Function {
            name: "new",
            doc: "How a tween plays. Left out: 1 second, `Enum.EasingStyle.Quad`, `Enum.EasingDirection.Out`, no repeats, no reversing and no delay. The style and direction can also be item names, such as `\"Sine\"`.",
            params: &[
                ("time?", "number"),
                ("easingStyle?", "EnumEasingStyle"),
                ("easingDirection?", "EnumEasingDirection"),
                ("repeatCount?", "number"),
                ("reverses?", "boolean"),
                ("delayTime?", "number"),
            ],
            returns: "TweenInfo",
        }],
    },
    Library {
        global: "RaycastParams",
        doc: "Creates RaycastParams values.",
        constants: &[],
        functions: &[Function {
            name: "new",
            doc: "Params that find every part scripts can query. `fields` sets some at once: `RaycastParams.new({FilterDescendantsInstances = {character}})`.",
            params: &[("fields?", "{[string]: any}")],
            returns: "RaycastParams",
        }],
    },
    Library {
        global: "OverlapParams",
        doc: "Creates OverlapParams values.",
        constants: &[],
        functions: &[Function {
            name: "new",
            doc: "Params that list every part scripts can query. `fields` sets some at once: `OverlapParams.new({MaxParts = 10})`.",
            params: &[("fields?", "{[string]: any}")],
            returns: "OverlapParams",
        }],
    },
    Library {
        global: "task",
        doc: "Pauses scripts and runs functions later, without stopping the game.",
        constants: &[],
        functions: &[
            Function {
                name: "wait",
                doc: "Pauses this code for `seconds` (left out: until the next frame), while the game and other scripts keep running. Returns the seconds that really passed.",
                params: &[("seconds?", "number")],
                returns: "number",
            },
            Function {
                name: "spawn",
                doc: "Runs `callback` right away with the given arguments, until it finishes or waits, then carries on here. An error inside it is reported without stopping this code.",
                params: &[("callback", "(...any) -> ()"), ("...", "any")],
                returns: "thread",
            },
            Function {
                name: "delay",
                doc: "Runs `callback` with the given arguments after `seconds`, without pausing this code.",
                params: &[
                    ("seconds", "number"),
                    ("callback", "(...any) -> ()"),
                    ("...", "any"),
                ],
                returns: "thread",
            },
            Function {
                name: "defer",
                doc: "Runs `callback` (or resumes a thread) with the given arguments at the next frame step, after this code has finished or paused.",
                params: &[("callback", "(...any) -> ()"), ("...", "any")],
                returns: "thread",
            },
            Function {
                name: "cancel",
                doc: "Stops `thread` (from `task.spawn`, `task.delay` or `task.defer`) for good: it doesn't start or resume again. It can't stop the code running now.",
                params: &[("thread", "thread")],
                returns: "()",
            },
            Function {
                name: "synchronize",
                doc: "Does nothing: every script runs on one thread, so there's nothing to wait for. For code written for parallel Luau.",
                params: &[],
                returns: "()",
            },
            Function {
                name: "desynchronize",
                doc: "Does nothing: every script runs on one thread. For code written for parallel Luau.",
                params: &[],
                returns: "()",
            },
        ],
    },
];

pub(super) const ENUM_GLOBAL_DOC: &str =
    "Every enum, such as `Enum.Material`, `Enum.PartType` and `Enum.KeyCode`.";
