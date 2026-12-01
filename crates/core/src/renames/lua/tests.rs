use super::*;

fn updated(source: &str) -> String {
    update_lua(source).source
}

#[test]
fn globals_and_value_types_take_the_names_now() {
    assert_eq!(
        updated(
            "local p = workspace.Part\np.CFrame = CFrame.new(0, 1, 0) * CFrame.Angles(0, 1, 0)\n"
        ),
        "local p = world.Part\np.Transform = Transform.new(0, 1, 0) * Transform.Angles(0, 1, 0)\n"
    );
    assert_eq!(
        updated("label.TextColor3 = Color3.fromRGB(1, 2, 3)\nlabel.Size = UDim2.new(1, 0, 0, 20)"),
        "label.TextColor = Color.fromRGB(1, 2, 3)\nlabel.Size = Span2.new(1, 0, 0, 20)"
    );
    assert_eq!(
        updated("print('a'..workspace.Name)"),
        "print('a'..world.Name)"
    );
}

#[test]
fn class_and_service_strings_take_the_names_now() {
    let source = r#"
local Players = game:GetService("Players")
local input = game:GetService("UserInputService")
local stored = game:GetService("ReplicatedStorage")
local event = Instance.new("RemoteEvent")
local panel = Instance.new("Frame", gui)
if hit.Parent:FindFirstChildOfClass("Humanoid") then end
if part:IsA("SpawnLocation") or part.ClassName == "ClickDetector" then end
local avatar = character:WaitForChild("Humanoid")
local stats = player:FindFirstChild("leaderstats")
folder.Name = "leaderstats"
local world = game.Workspace
part:GetPropertyChangedSignal("CFrame"):Connect(print)
if typeof(value) == "Color3" then end
"#;
    let expected = r#"
local Players = game:GetService("Players")
local input = game:GetService("InputService")
local stored = game:GetService("SharedStorage")
local event = Instance.new("NetworkEvent")
local panel = Instance.new("Panel", gui)
if hit.Parent:FindFirstChildOfClass("Avatar") then end
if part:IsA("SpawnPoint") or part.ClassName == "Clickable" then end
local avatar = character:WaitForChild("Avatar")
local stats = player:FindFirstChild("scoreboard")
folder.Name = "scoreboard"
local world = game.World
part:GetPropertyChangedSignal("Transform"):Connect(print)
if typeof(value) == "Color" then end
"#;
    assert_eq!(updated(source), expected);
}

#[test]
fn run_service_events_change_only_when_reached_from_run_service() {
    let source = r#"
local RunService = game:GetService("RunService")
local rs = game.RunService
RunService.Heartbeat:Connect(step)
rs.RenderStepped:Connect(draw)
game:GetService("RunService").Stepped:Connect(physics)
if rs:IsStudio() then end
door.Heartbeat = 1
"#;
    let expected = r#"
local RunService = game:GetService("RunService")
local rs = game.RunService
RunService.Update:Connect(step)
rs.BeforeRender:Connect(draw)
game:GetService("RunService").BeforePhysics:Connect(physics)
if rs:IsEditor() then end
door.Heartbeat = 1
"#;
    assert_eq!(updated(source), expected);
}

#[test]
fn type_annotations_take_the_names_now() {
    assert_eq!(
        updated(
            "local f: Frame = x :: TextLabel\nlocal function g(h: Humanoid): CFrame end\ntype T = Color3\nlocal u: UDim? = nil"
        ),
        "local f: Panel = x :: Label\nlocal function g(h: Avatar): Transform end\ntype T = Color\nlocal u: Span? = nil"
    );
}

#[test]
fn comments_other_strings_and_the_scripts_own_names_stay() {
    let source = r#"
-- workspace, CFrame and "Humanoid" in a comment
--[[ Color3.new ]]
print("Frame", "workspace", [[CFrame]], `{workspace.Name}`)
local Frame = script.Parent
Frame.Visible = true
local remote = stored.RemoteEvent
part:SetAttribute("Humanoid", 1)
"#;
    let update = update_lua(source);
    assert_eq!(update.source, source);
    assert!(update.changes.is_empty());
    assert!(update.kept.is_empty());
}

#[test]
fn a_global_the_script_declares_is_kept() {
    let source = "local world = 1\nworkspace.Part.CFrame = CFrame.new()\n";
    let update = update_lua(source);
    assert_eq!(
        update.source,
        "local world = 1\nworkspace.Part.Transform = Transform.new()\n"
    );
    assert_eq!(update.kept, ["workspace"]);

    let source = "local function move(CFrame) part.CFrame = CFrame end\n";
    assert_eq!(
        updated(source),
        "local function move(CFrame) part.Transform = CFrame end\n"
    );
}

#[test]
fn changes_say_where_they_are_and_a_second_run_changes_nothing() {
    let source = "local a = 1\nlocal b = workspace\n\nlocal c = Color3.new()\n";
    let update = update_lua(source);
    assert_eq!(
        update.changes,
        [
            NameChange {
                line: 2,
                old: "workspace".into(),
                new: "world".into()
            },
            NameChange {
                line: 4,
                old: "Color3".into(),
                new: "Color".into()
            },
        ]
    );
    assert_eq!(update_lua(&update.source).source, update.source);
    assert!(update_lua(&update.source).changes.is_empty());
}

#[test]
fn odd_tokens_dont_trip_it() {
    for source in [
        "",
        "\"unterminated",
        "--[==[ never closed",
        "local x = [=[ a ]] b ]=] .. workspace.Name",
        "local n = 1e+5 + 0x1F + .5 + 3 ..workspace.Name",
        "local s = 'a\\'b' .. workspace.Name",
        "é = workspace",
    ] {
        let update = update_lua(source);
        assert!(
            !update.source.contains("workspace.Name") || source.contains("never"),
            "{source}"
        );
    }
}
