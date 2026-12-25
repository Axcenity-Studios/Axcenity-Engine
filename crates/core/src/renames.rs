//! The names Axcenity used before it took names of its own (2026-12-01,
//! `docs/research/naming.md`, ADR-0055), and what each is called now.
//!
//! Every old name keeps working: world files, scripts and paths that use one
//! find the same thing by its new name. Nothing writes an old name.

use crate::ClassName;

mod lua;
pub use lua::{CHILDREN, LuaUpdate, NameChange, any_member, update_lua};

/// Old class names and the classes they name now. `ClassName::from_name`
/// reads these, so world files, `Instance.new`, `IsA` and `GetService` take
/// either name.
pub const CLASSES: &[(&str, ClassName)] = &[
    ("DataModel", ClassName::DataModel),
    ("Workspace", ClassName::Workspace),
    ("ReplicatedStorage", ClassName::ReplicatedStorage),
    ("ServerScriptService", ClassName::ServerScriptService),
    ("StarterPlayer", ClassName::StarterPlayer),
    ("StarterPlayerScripts", ClassName::StarterPlayerScripts),
    ("TextChatService", ClassName::TextChatService),
    ("CFrameValue", ClassName::CFrameValue),
    ("Color3Value", ClassName::Color3Value),
    ("ScreenGui", ClassName::ScreenGui),
    ("BillboardGui", ClassName::BillboardGui),
    ("Frame", ClassName::Frame),
    ("TextLabel", ClassName::TextLabel),
    ("TextButton", ClassName::TextButton),
    ("ImageLabel", ClassName::ImageLabel),
    ("TextBox", ClassName::TextBox),
    ("ScrollingFrame", ClassName::ScrollingFrame),
    ("LocalScript", ClassName::LocalScript),
    ("RemoteEvent", ClassName::RemoteEvent),
    ("RemoteFunction", ClassName::RemoteFunction),
    ("BindableEvent", ClassName::BindableEvent),
    ("BindableFunction", ClassName::BindableFunction),
    ("Humanoid", ClassName::Humanoid),
    ("HumanoidDescription", ClassName::HumanoidDescription),
    ("SpawnLocation", ClassName::SpawnLocation),
    ("UnionOperation", ClassName::UnionOperation),
    ("NegateOperation", ClassName::NegateOperation),
    ("ProximityPrompt", ClassName::ProximityPrompt),
    ("ClickDetector", ClassName::ClickDetector),
];

/// Old names of the engine's services that aren't Instances, and their
/// names now, for `GetService` and `game.<name>`.
pub const SERVICES: &[(&str, &str)] = &[
    ("ReplicatedFirst", "LoadFirst"),
    ("UserInputService", "InputService"),
    ("ContextActionService", "ActionService"),
    ("CollectionService", "TagService"),
    ("Debris", "Cleanup"),
];

/// Old names of script globals, and their names now.
pub const GLOBALS: &[(&str, &str)] = &[
    ("workspace", "world"),
    ("CFrame", "Transform"),
    ("Color3", "Color"),
    ("UDim2", "Span2"),
];

/// Old names of value types, and their names now. `typeof` and messages
/// give the name now; attribute and save tags take either.
pub const TYPES: &[(&str, &str)] = &[
    ("CFrame", "Transform"),
    ("Color3", "Color"),
    ("UDim", "Span"),
    ("UDim2", "Span2"),
];

/// Old names of members (properties, events and methods) of one class, and
/// their names now. `None` for the class means every class that has it.
/// `Instance::property`, `World::set_property` and scripts read these.
pub const MEMBERS: &[(Option<ClassName>, &str, &str)] = &[
    (None, "CFrame", "Transform"),
    (None, "WorldCFrame", "WorldTransform"),
    (Some(ClassName::Spline), "GetCFrameAt", "GetTransformAt"),
    (Some(ClassName::Decal), "Color3", "Color"),
    (Some(ClassName::ProjectedDecal), "Color3", "Color"),
    (None, "BackgroundColor3", "BackgroundColor"),
    (None, "TextColor3", "TextColor"),
    (None, "StudsOffset", "UnitsOffset"),
    (None, "StudsPerTileU", "UnitsPerTileU"),
    (None, "StudsPerTileV", "UnitsPerTileV"),
    (
        Some(ClassName::Players),
        "CreateHumanoidModelFromDescription",
        "CreateAvatarFromLook",
    ),
];

/// Old names of properties that only saved files (worlds, sequences) still
/// read, and their names now. Unlike [`MEMBERS`], scripts and the luau-lsp
/// definitions don't take them, because the old name is something else
/// now: Camera's `Shake` is the method that shakes the view, and its rig's
/// shake was saved as `Shake` from 2026-12-23 until it became `ShakeStyle`.
pub const SAVED_MEMBERS: &[(ClassName, &str, &str)] = &[(ClassName::Camera, "Shake", "ShakeStyle")];

/// Old names of `RunService`'s events and methods, and their names now.
pub const RUN_SERVICE: &[(&str, &str)] = &[
    ("Heartbeat", "Update"),
    ("Stepped", "BeforePhysics"),
    ("RenderStepped", "BeforeRender"),
    ("IsStudio", "IsEditor"),
];

/// The class an old class name stands for.
pub fn class(old: &str) -> Option<ClassName> {
    CLASSES
        .iter()
        .find(|(name, _)| *name == old)
        .map(|&(_, class)| class)
}

/// The name now of an engine service (not an Instance) called `old`.
pub fn service(old: &str) -> Option<&'static str> {
    lookup(SERVICES, old)
}

/// The name now of the value type called `old`, such as `"Transform"` for
/// `"CFrame"`.
pub fn value_type(old: &str) -> Option<&'static str> {
    lookup(TYPES, old)
}

/// The name now of a script global called `old`.
pub fn global(old: &str) -> Option<&'static str> {
    lookup(GLOBALS, old)
}

/// The name now of `RunService` member `old`.
pub fn run_service(old: &str) -> Option<&'static str> {
    lookup(RUN_SERVICE, old)
}

/// The name now of `class`'s property `old` as a saved file has it
/// ([`SAVED_MEMBERS`]).
pub fn saved_member(class: ClassName, old: &str) -> Option<&'static str> {
    SAVED_MEMBERS
        .iter()
        .find(|&&(on, name, _)| on == class && name == old)
        .map(|&(_, _, new)| new)
}

/// The name now of a saved property `old` of any class
/// ([`SAVED_MEMBERS`]), for files that don't say the class, such as a
/// sequence's tracks.
pub fn saved_property(old: &str) -> Option<&'static str> {
    SAVED_MEMBERS
        .iter()
        .find(|&&(_, name, _)| name == old)
        .map(|&(_, _, new)| new)
}

/// The name now of `class`'s member `old`.
pub fn member(class: ClassName, old: &str) -> Option<&'static str> {
    MEMBERS
        .iter()
        .find(|(on, name, _)| *name == old && on.is_none_or(|on| on == class))
        .map(|&(_, _, new)| new)
}

/// The old names of `class`'s member called `now` today, for reading what
/// was saved under one, such as `"StudsOffset"` for `"UnitsOffset"`.
pub fn old_member_names(class: ClassName, now: &str) -> impl Iterator<Item = &'static str> + '_ {
    MEMBERS
        .iter()
        .filter(move |(on, _, new)| *new == now && on.is_none_or(|on| on == class))
        .map(|&(_, old, _)| old)
}

/// What an old service's name is now, for finding a service child of the
/// game (or of PlayerSetup) by an old name: `"Workspace"` is `"World"`.
pub fn service_child(old: &str) -> Option<&'static str> {
    class(old).map(ClassName::as_str).or_else(|| service(old))
}

fn lookup(table: &[(&'static str, &'static str)], old: &str) -> Option<&'static str> {
    table
        .iter()
        .find(|(name, _)| *name == old)
        .map(|&(_, new)| new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_old_name_differs_from_every_name_now() {
        for (old, class) in CLASSES {
            assert_ne!(*old, class.as_str(), "{old} wasn't renamed");
            assert_eq!(ClassName::from_name(old), Some(*class), "{old}");
            assert!(
                ClassName::ALL.iter().all(|other| other.as_str() != *old),
                "{old} is a class's name now too"
            );
        }
        for (old, new) in SERVICES
            .iter()
            .chain(GLOBALS)
            .chain(RUN_SERVICE)
            .chain(TYPES)
        {
            assert_ne!(old, new);
        }
    }

    #[test]
    fn old_service_names_find_the_service_now() {
        assert_eq!(service_child("Workspace"), Some("World"));
        assert_eq!(service_child("ReplicatedStorage"), Some("SharedStorage"));
        assert_eq!(service_child("UserInputService"), Some("InputService"));
        assert_eq!(service_child("Players"), None);
    }

    #[test]
    fn old_class_names_answer_is_a_and_class_lookups() {
        assert!(ClassName::Workspace.is_a("Workspace"));
        assert!(ClassName::Workspace.is_a("World"));
        assert!(ClassName::Workspace.is_named("Workspace"));
        assert!(!ClassName::Players.is_named("Workspace"));
        assert_eq!(
            ClassName::from_name("CFrameValue"),
            Some(ClassName::CFrameValue)
        );
    }

    #[test]
    fn old_member_names_belong_to_their_classes() {
        assert_eq!(member(ClassName::Part, "CFrame"), Some("Transform"));
        assert_eq!(member(ClassName::Decal, "Color3"), Some("Color"));
        assert_eq!(member(ClassName::Part, "Color3"), None);
        assert_eq!(value_type("UDim2"), Some("Span2"));
        assert_eq!(
            member(ClassName::Frame, "BackgroundColor3"),
            Some("BackgroundColor")
        );
    }

    #[test]
    fn old_ui_class_names_make_the_same_elements() {
        assert_eq!(
            ClassName::from_name("TextButton"),
            Some(ClassName::TextButton)
        );
        assert_eq!(ClassName::from_name("Button"), Some(ClassName::TextButton));
        assert_eq!(ClassName::TextButton.as_str(), "Button");
        assert!(ClassName::ScrollingFrame.is_a("ScrollingFrame"));
    }

    #[test]
    fn old_script_and_network_class_names_find_the_same_classes() {
        assert_eq!(ClassName::LocalScript.as_str(), "ClientScript");
        assert!(ClassName::LocalScript.is_a("LocalScript"));
        assert!(ClassName::LocalScript.is_a("Script"));
        assert_eq!(
            ClassName::from_name("RemoteEvent"),
            Some(ClassName::RemoteEvent)
        );
        assert_eq!(ClassName::BindableFunction.as_str(), "ScriptFunction");
    }

    #[test]
    fn a_child_named_after_its_class_is_found_by_either_name() {
        let mut world = crate::World::new();
        let model = world.create(ClassName::Model).unwrap();
        let old = world.create(ClassName::Humanoid).unwrap();
        world.set_name(old, "Humanoid").unwrap();
        world.set_parent(old, Some(model)).unwrap();
        assert_eq!(world.find_first_child(model, "Avatar"), Some(old));
        let other = world.create(ClassName::Model).unwrap();
        let new = world.create(ClassName::Humanoid).unwrap();
        world.set_parent(new, Some(other)).unwrap();
        assert_eq!(world.get(new).unwrap().name(), "Avatar");
        assert_eq!(world.find_first_child(other, "Humanoid"), Some(new));
        // Only a child of that class.
        let folder = world.create(ClassName::Folder).unwrap();
        world.set_name(folder, "Avatar").unwrap();
        world.set_parent(folder, Some(model)).unwrap();
        assert_eq!(world.find_first_child(other, "Folder"), None);
    }
}
