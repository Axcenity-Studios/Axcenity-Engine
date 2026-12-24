//! Short usage examples for the API's most used entries, shown on their page
//! of the editor's API Reference and in the generated reference pages
//! (`documentation/api/`). Each is checked: its entry must exist and its
//! code must compile (`every_example_names_a_real_entry_and_compiles`).
//!
//! Keep them short and runnable as they stand in a Script (or a LocalScript,
//! for input and UI), naming objects a reader would recognise.

/// `(qualified name, Luau)`: the entry as `api_example` looks it up, such as
/// `Instance.FindFirstChild` or `task.wait`.
pub(super) const EXAMPLES: &[(&str, &str)] = &[
    (
        "Instance.new",
        r#"local part = Instance.new("Part")
part.Size = Vector3.new(4, 1, 4)
part.Position = Vector3.new(0, 10, 0)
part.Parent = world"#,
    ),
    (
        "Instance.FindFirstChild",
        r#"local door = world:FindFirstChild("Door")
if door then
	door.Transparency = 0.5
end"#,
    ),
    (
        "Instance.WaitForChild",
        r#"local gui = world:WaitForChild("MainMenu", 10)
if gui == nil then
	print("The menu never arrived")
end"#,
    ),
    (
        "Instance.GetChildren",
        r#"for _, child in world.Coins:GetChildren() do
	child.Transparency = 0
end"#,
    ),
    (
        "Instance.IsA",
        r#"for _, thing in world:GetDescendants() do
	if thing:IsA("Part") then
		thing.Anchored = true
	end
end"#,
    ),
    (
        "Instance.Clone",
        r#"local copy = world.Crate:Clone()
copy.Position = world.Crate.Position + Vector3.new(0, 5, 0)
copy.Parent = world"#,
    ),
    (
        "Instance.Destroy",
        r#"local coin = world.Coin
coin.Touched:Connect(function()
	coin:Destroy()
end)"#,
    ),
    (
        "Instance.SetAttribute",
        r#"local chest = world.Chest
chest:SetAttribute("Gold", 50)
print(chest:GetAttribute("Gold"))"#,
    ),
    (
        "Instance.GetPropertyChangedSignal",
        r#"local lamp = world.Lamp
lamp:GetPropertyChangedSignal("Color"):Connect(function()
	print("The lamp is now", lamp.Color)
end)"#,
    ),
    (
        "Instance.Changed",
        r#"world.Door.Changed:Connect(function(property)
	print("Door changed:", property)
end)"#,
    ),
    (
        "Instance.ChildAdded",
        r#"world.ChildAdded:Connect(function(child)
	print(child.Name, "was added to the World")
end)"#,
    ),
    (
        "Game.GetService",
        r#"local TweenService = game:GetService("TweenService")
local Players = game:GetService("Players")"#,
    ),
    (
        "Part.Touched",
        r#"local pad = world.Pad
pad.Touched:Connect(function(other)
	print(other.Name, "touched the pad")
end)"#,
    ),
    (
        "Part.Anchored",
        r#"local bridge = world.Bridge
task.wait(3)
bridge.Anchored = false -- it falls"#,
    ),
    (
        "Part.ApplyImpulse",
        r#"local ball = world.Ball
ball:ApplyImpulse(Vector3.new(0, 500, 0))"#,
    ),
    (
        "Part.Color",
        r#"world.Wall.Color = Color.fromRGB(200, 60, 40)"#,
    ),
    (
        "Model.PivotTo",
        r#"local house = world.House
house:PivotTo(Transform.new(0, 0, 50) * Transform.Angles(0, math.rad(90), 0))"#,
    ),
    (
        "World.Raycast",
        r#"local hit = world:Raycast(Vector3.new(0, 50, 0), Vector3.new(0, -100, 0))
if hit then
	print("Ground at", hit.Position, "on", hit.Instance.Name)
end"#,
    ),
    (
        "World.GetPartBoundsInRadius",
        r#"for _, part in world:GetPartBoundsInRadius(Vector3.new(0, 0, 0), 10) do
	print(part.Name, "is near the middle")
end"#,
    ),
    (
        "task.wait",
        r#"while true do
	task.wait(1)
	print("Another second")
end"#,
    ),
    (
        "task.spawn",
        r#"task.spawn(function()
	task.wait(2)
	print("This runs alongside")
end)
print("This runs first")"#,
    ),
    (
        "task.delay",
        r#"task.delay(5, function()
	world.Door.CanCollide = false
end)"#,
    ),
    (
        "Signal.Connect",
        r#"local connection = world.Button.Touched:Connect(function()
	print("Pressed")
end)
task.wait(10)
connection:Disconnect()"#,
    ),
    (
        "Vector3.new",
        r#"local a = Vector3.new(1, 2, 3)
local b = Vector3.new(4, 0, 0)
print(a + b, a.Magnitude, (b - a).Unit)"#,
    ),
    (
        "Transform.lookAt",
        r#"local turret = world.Turret
turret.Transform = Transform.lookAt(turret.Position, world.Target.Position)"#,
    ),
    (
        "Color.fromRGB",
        r#"world.Sign.Color = Color.fromRGB(255, 200, 0)"#,
    ),
    (
        "Span2.fromScale",
        r#"local panel = world.HUD.Panel
panel.Size = Span2.fromScale(0.5, 0.25)
panel.Position = Span2.new(0.5, -100, 0, 20)"#,
    ),
    (
        "TweenService.Create",
        r#"local TweenService = game:GetService("TweenService")
local door = world.Door
local info = TweenInfo.new(1, Enum.EasingStyle.Quad, Enum.EasingDirection.Out)
local tween = TweenService:Create(door, info, { Position = door.Position + Vector3.new(0, 8, 0) })
tween:Play()"#,
    ),
    (
        "RunService.Update",
        r#"local RunService = game:GetService("RunService")
local spinner = world.Spinner
RunService.Update:Connect(function(dt)
	spinner.Transform = spinner.Transform * Transform.Angles(0, dt, 0)
end)"#,
    ),
    (
        "InputService.InputBegan",
        r#"-- In a ClientScript
local InputService = game:GetService("InputService")
InputService.InputBegan:Connect(function(input)
	if input.KeyCode == Enum.KeyCode.E then
		print("E pressed")
	end
end)"#,
    ),
    (
        "TagService.GetTagged",
        r#"local TagService = game:GetService("TagService")
for _, lamp in TagService:GetTagged("Lamp") do
	lamp.Material = Enum.Material.Neon
end"#,
    ),
    (
        "Cleanup.AddItem",
        r#"local Cleanup = game:GetService("Cleanup")
local spark = Instance.new("Part")
spark.Parent = world
Cleanup:AddItem(spark, 2)"#,
    ),
    (
        "Players.PlayerAdded",
        r#"local Players = game:GetService("Players")
Players.PlayerAdded:Connect(function(player)
	print(player.DisplayName, "joined")
end)"#,
    ),
    (
        "NetworkEvent.FireServer",
        r#"-- In a ClientScript
local shout = game.SharedStorage.Shout
shout:FireServer("Hello")"#,
    ),
    (
        "NetworkEvent.OnServerEvent",
        r#"local shout = game.SharedStorage.Shout
shout.OnServerEvent:Connect(function(player, message)
	print(player.Name, "says", message)
end)"#,
    ),
    (
        "Sound.Play",
        r#"local chime = world.Bell.Chime
chime:Play()
chime.Ended:Connect(function()
	print("Done")
end)"#,
    ),
    (
        "Animator.SetTrigger",
        r#"local animator = world.Hero.Animator
animator:SetNumber("Speed", 12)
animator:SetTrigger("Jump")"#,
    ),
    (
        "Animator.LoadAnimation",
        r#"local animator = world.Hero.Animator
local wave = animator:LoadAnimation(world.Hero.Wave)
wave:Play(0.2)"#,
    ),
    (
        "Button.Activated",
        r#"-- In a ClientScript
local menu = world.MainMenu
menu.Buttons.Play.Activated:Connect(function()
	menu.Enabled = false
end)"#,
    ),
    (
        "InteractPrompt.Triggered",
        r#"local prompt = world.Door.InteractPrompt
prompt.Triggered:Connect(function(player)
	world.Door.CanCollide = false
end)"#,
    ),
    (
        "Avatar.TakeDamage",
        r#"local lava = world.Lava
lava.Touched:Connect(function(other)
	local humanoid = other.Parent:FindFirstChildOfClass("Avatar")
	if humanoid then
		humanoid:TakeDamage(10)
	end
end)"#,
    ),
    (
        "SaveService.SaveSlot",
        r#"local SaveService = game:GetService("SaveService")
SaveService:SaveSlot(1)
if SaveService:HasSlot(1) then
	SaveService:LoadSlot(1)
end"#,
    ),
    (
        "LevelService.LoadLevel",
        r#"local LevelService = game:GetService("LevelService")
LevelService:LoadLevel("Castle", "Gate")"#,
    ),
    (
        "ParticleEmitter.Emit",
        r#"world.Fireworks.ParticleEmitter:Emit(50)"#,
    ),
    (
        "ConsoleService.RegisterCommand",
        r#"local ConsoleService = game:GetService("ConsoleService")
ConsoleService:RegisterCommand("heal", "Fills everyone's health", function(player)
	print(player.Name, "asked to heal")
end)"#,
    ),
    // Scripting priority 2 (PR 5): more of the most used entries.
    (
        "Vector3.Magnitude",
        r#"local offset = world.Player.Position - world.Goal.Position
if offset.Magnitude < 10 then
	print("Almost there!")
end"#,
    ),
    (
        "Vector3.Unit",
        r#"local direction = (world.Target.Position - world.Cannon.Position).Unit
world.Ball.AssemblyLinearVelocity = direction * 80"#,
    ),
    (
        "Vector3.Lerp",
        r#"local from = Vector3.new(0, 5, 0)
local to = Vector3.new(20, 5, 0)
world.Platform.Position = from:Lerp(to, 0.5) -- halfway"#,
    ),
    (
        "Vector3.Dot",
        r#"local door = world.Door
local toPlayer = (world.Player.Position - door.Position).Unit
if door.Transform.LookVector:Dot(toPlayer) > 0 then
	print("The player is in front of the door")
end"#,
    ),
    (
        "Vector2.new",
        r#"local center = Vector2.new(400, 300)
print(center.X, center.Y)"#,
    ),
    (
        "Transform.new",
        r#"-- A position, then a position looking at a point.
world.Crate.Transform = Transform.new(0, 3, 0)
world.Camera.Transform = Transform.new(Vector3.new(0, 10, 20), Vector3.new(0, 0, 0))"#,
    ),
    (
        "Transform.Angles",
        r#"local part = world.Spinner
part.Transform = part.Transform * Transform.Angles(0, math.rad(45), 0)"#,
    ),
    (
        "Transform.LookVector",
        r#"local cannon = world.Cannon
local ball = world.Ball
ball.Position = cannon.Position + cannon.Transform.LookVector * 4
ball.AssemblyLinearVelocity = cannon.Transform.LookVector * 100"#,
    ),
    (
        "Transform.ToWorldSpace",
        r#"local car = world.Car
-- A point 2 units above and 5 behind the car, wherever it faces.
local behind = car.Transform:ToWorldSpace(Transform.new(0, 2, 5))
world.Camera.Transform = behind"#,
    ),
    (
        "Color.fromHSV",
        r#"-- Cycle a part through the rainbow.
local hue = 0
while true do
	hue = (hue + 0.01) % 1
	world.Disco.Color = Color.fromHSV(hue, 1, 1)
	task.wait()
end"#,
    ),
    (
        "Span2.new",
        r#"local button = script.Parent
-- Scale and offset: full width less 20 pixels, 40 pixels tall.
button.Size = Span2.new(1, -20, 0, 40)"#,
    ),
    (
        "TweenInfo.new",
        r#"local TweenService = game:GetService("TweenService")
local info = TweenInfo.new(2, Enum.EasingStyle.Quad, Enum.EasingDirection.Out, -1, true)
TweenService:Create(world.Platform, info, { Position = Vector3.new(0, 20, 0) }):Play()"#,
    ),
    (
        "Tween.Completed",
        r#"local TweenService = game:GetService("TweenService")
local tween = TweenService:Create(world.Door, TweenInfo.new(1), { Transparency = 1 })
tween.Completed:Connect(function()
	world.Door.CanCollide = false
end)
tween:Play()"#,
    ),
    (
        "Random.new",
        r#"local random = Random.new()
local x = random:NextNumber(-50, 50)
local coins = random:NextInteger(1, 6)
print(x, coins)"#,
    ),
    (
        "Signal.Once",
        r#"world.Button.Touched:Once(function(hit)
	print(hit.Name, "pressed the button first")
end)"#,
    ),
    (
        "Signal.Wait",
        r#"local Players = game:GetService("Players")
local player = Players.PlayerAdded:Wait()
print(player.Name, "joined first")"#,
    ),
    (
        "Connection.Disconnect",
        r#"local connection
connection = world.Lava.Touched:Connect(function(hit)
	print(hit.Name, "touched the lava")
	connection:Disconnect() -- only the first touch
end)"#,
    ),
    (
        "RunService.BeforeRender",
        r#"-- In a ClientScript: runs before each frame is drawn.
local RunService = game:GetService("RunService")
RunService.BeforeRender:Connect(function(deltaTime)
	world.Compass.Orientation += Vector3.new(0, 90 * deltaTime, 0)
end)"#,
    ),
    (
        "RunService.IsServer",
        r#"local RunService = game:GetService("RunService")
if RunService:IsServer() then
	print("Running on the server")
else
	print("Running on a player's device")
end"#,
    ),
    (
        "InputService.IsKeyDown",
        r#"local InputService = game:GetService("InputService")
game:GetService("RunService").Update:Connect(function()
	if InputService:IsKeyDown(Enum.KeyCode.LeftShift) then
		print("Sprinting")
	end
end)"#,
    ),
    (
        "ActionService.BindAction",
        r#"local ActionService = game:GetService("ActionService")
local function reload(actionName, inputState)
	if inputState == Enum.UserInputState.Begin then
		print("Reloading")
	end
end
ActionService:BindAction("Reload", reload, true, Enum.KeyCode.R)"#,
    ),
    (
        "TagService.AddTag",
        r#"local TagService = game:GetService("TagService")
TagService:AddTag(world.Spikes, "Hazard")
for _, hazard in TagService:GetTagged("Hazard") do
	hazard.Color = Color.fromRGB(255, 0, 0)
end"#,
    ),
    (
        "TagService.GetInstanceAddedSignal",
        r#"local TagService = game:GetService("TagService")
TagService:GetInstanceAddedSignal("Coin"):Connect(function(coin)
	coin.Transparency = 0
end)"#,
    ),
    (
        "HttpService.JSONEncode",
        r#"local HttpService = game:GetService("HttpService")
local text = HttpService:JSONEncode({ level = 3, coins = { 1, 2, 3 } })
local back = HttpService:JSONDecode(text)
print(text, back.level)"#,
    ),
    (
        "Instance.GetDescendants",
        r#"for _, item in world.House:GetDescendants() do
	if item:IsA("BasePart") then
		item.Anchored = true
	end
end"#,
    ),
    (
        "Instance.FindFirstChildOfClass",
        r#"local character = world:FindFirstChild("Hero")
local humanoid = character and character:FindFirstChildOfClass("Avatar")
if humanoid then
	humanoid.WalkSpeed = 24
end"#,
    ),
    (
        "Instance.FindFirstAncestorOfClass",
        r#"world.Lava.Touched:Connect(function(hit)
	local model = hit:FindFirstAncestorOfClass("Model")
	if model then
		print(model.Name, "touched the lava")
	end
end)"#,
    ),
    (
        "Instance.GetAttribute",
        r#"local door = world.Door
local key = door:GetAttribute("KeyColor") or "Red"
print("This door needs the", key, "key")"#,
    ),
    (
        "Instance.GetAttributeChangedSignal",
        r#"local door = world.Door
door:GetAttributeChangedSignal("Open"):Connect(function()
	door.CanCollide = not door:GetAttribute("Open")
end)"#,
    ),
    (
        "Instance.Destroying",
        r#"world.Bomb.Destroying:Connect(function()
	print("The bomb is gone")
end)"#,
    ),
    (
        "Instance.ClearAllChildren",
        r#"-- Empty the folder of last round's coins.
world.Coins:ClearAllChildren()"#,
    ),
    (
        "Instance.Parent",
        r#"local coin = world.Coin:Clone()
coin.Position = Vector3.new(10, 3, 0)
coin.Parent = world -- it appears once it has a parent"#,
    ),
    (
        "Part.Transparency",
        r#"local wall = world.SecretWall
for i = 0, 10 do
	wall.Transparency = i / 10
	task.wait(0.05)
end
wall.CanCollide = false"#,
    ),
    (
        "Part.CanCollide",
        r#"world.GhostDoor.CanCollide = false -- players walk through it"#,
    ),
    (
        "Part.Material",
        r#"world.Floor.Material = Enum.Material.Wood"#,
    ),
    (
        "Part.Size",
        r#"local balloon = world.Balloon
for _ = 1, 20 do
	balloon.Size += Vector3.new(0.2, 0.2, 0.2)
	task.wait(0.1)
end"#,
    ),
    (
        "Part.Position",
        r#"local platform = world.Platform
local start = platform.Position
while true do
	platform.Position = start + Vector3.new(0, math.sin(os.clock()) * 5, 0)
	task.wait()
end"#,
    ),
    (
        "Part.AssemblyLinearVelocity",
        r#"-- A jump pad: throw whatever touches it upwards.
world.JumpPad.Touched:Connect(function(hit)
	if not hit.Anchored then
		hit.AssemblyLinearVelocity = Vector3.new(0, 80, 0)
	end
end)"#,
    ),
    (
        "Part.TouchEnded",
        r#"local plate = world.PressurePlate
plate.Touched:Connect(function()
	plate.Color = Color.fromRGB(0, 255, 0)
end)
plate.TouchEnded:Connect(function()
	plate.Color = Color.fromRGB(255, 0, 0)
end)"#,
    ),
    (
        "Model.GetPivot",
        r#"local house = world.House
local where = house:GetPivot()
house:PivotTo(where * Transform.new(0, 0, -10)) -- move it 10 units forward"#,
    ),
    (
        "Avatar.Died",
        r#"local humanoid = world.Hero:WaitForChild("Avatar")
humanoid.Died:Connect(function()
	print("Game over")
end)"#,
    ),
    (
        "Avatar.MoveTo",
        r#"local guard = world.Guard.Avatar
guard:MoveTo(world.Gate.Position)
guard.MoveToFinished:Wait()
print("The guard reached the gate")"#,
    ),
    (
        "Avatar.WalkSpeed",
        r#"world.SpeedPad.Touched:Connect(function(hit)
	local humanoid = hit.Parent:FindFirstChildOfClass("Avatar")
	if humanoid then
		humanoid.WalkSpeed = 32
	end
end)"#,
    ),
    (
        "Avatar.Health",
        r#"local humanoid = world.Hero.Avatar
humanoid:GetPropertyChangedSignal("Health"):Connect(function()
	print("Health is now", humanoid.Health, "of", humanoid.MaxHealth)
end)"#,
    ),
    (
        "Avatar.ApplyDescription",
        r#"local Players = game:GetService("Players")
Players.PlayerAdded:Connect(function(player)
	player.CharacterAdded:Connect(function(character)
		local description = Instance.new("AvatarLook")
		description:SetItem("hair", "axcenity/hair-bob")
		description:SetParameter("height", 1.1)
		character:WaitForChild("Avatar"):ApplyDescription(description)
	end)
end)"#,
    ),
    (
        "AvatarLook.SetMaterialValue",
        r#"local humanoid = world.Hero.Avatar
local description = humanoid:GetAppliedDescription() or Instance.new("AvatarLook")
description:SetMaterialValue("Skin", "melanin", 0.4)
description:SetMaterialValue("Iris", "iris_tint", Color.fromRGB(90, 122, 154))
humanoid:ApplyDescription(description)"#,
    ),
    (
        "Players.CreateAvatarFromLook",
        r#"local description = Instance.new("AvatarLook")
description:SetItem("hair", "axcenity/hair-long")
description:RemoveItem("outerwear")
local guard = game:GetService("Players"):CreateAvatarFromLook(description)
guard.Name = "Guard"
guard:PivotTo(world.GuardPost.Transform)
guard.Parent = world"#,
    ),
    (
        "Players.PlayerRemoving",
        r#"local Players = game:GetService("Players")
Players.PlayerRemoving:Connect(function(player)
	print(player.Name, "left the game")
end)"#,
    ),
    (
        "Players.GetPlayers",
        r#"local Players = game:GetService("Players")
for _, player in Players:GetPlayers() do
	print(player.Name)
end"#,
    ),
    (
        "Players.LocalPlayer",
        r#"-- In a ClientScript: the player on this device.
local player = game:GetService("Players").LocalPlayer
print("Hello,", player.DisplayName)"#,
    ),
    (
        "Player.CharacterAdded",
        r#"local Players = game:GetService("Players")
Players.PlayerAdded:Connect(function(player)
	player.CharacterAdded:Connect(function(character)
		print(player.Name, "spawned as", character.Name)
	end)
end)"#,
    ),
    (
        "NetworkEvent.FireClient",
        r#"-- On the server: tell one player's device to show a message.
local message = game.SharedStorage.ShowMessage
game:GetService("Players").PlayerAdded:Connect(function(player)
	message:FireClient(player, "Welcome!")
end)"#,
    ),
    (
        "NetworkEvent.OnClientEvent",
        r#"-- In a ClientScript.
game.SharedStorage.ShowMessage.OnClientEvent:Connect(function(text)
	print("The server says:", text)
end)"#,
    ),
    (
        "NetworkFunction.InvokeServer",
        r#"-- In a ClientScript: ask the server and wait for its answer.
local coins = game.SharedStorage.GetCoins:InvokeServer()
print("I have", coins, "coins")"#,
    ),
    (
        "NetworkFunction.OnServerInvoke",
        r#"game.SharedStorage.GetCoins.OnServerInvoke = function(player)
	return player:GetAttribute("Coins") or 0
end"#,
    ),
    (
        "ScriptEvent.Fire",
        r#"local roundEnded = game.ServerStorage.RoundEnded
roundEnded.Event:Connect(function(winner)
	print(winner, "won the round")
end)
roundEnded:Fire("Red team")"#,
    ),
    (
        "Sound.Ended",
        r#"local music = world.Music
music.Ended:Connect(function()
	print("The song finished")
end)
music:Play()"#,
    ),
    (
        "Clickable.MouseClick",
        r#"world.Lever.Clickable.MouseClick:Connect(function(player)
	print(player.Name, "pulled the lever")
	world.Gate.Transparency = 1
	world.Gate.CanCollide = false
end)"#,
    ),
    (
        "ProgressBar.Track",
        r#"local loading = script.Parent.Loading
local tracker = loading.Bar:Track({"Map", "Sounds", "Players"}, loading.Status)
tracker:Run({
	{"Map", function() task.wait(1) end},
	{"Sounds", function() task.wait(0.5) end},
	{"Players", function() task.wait(0.5) end},
})
loading.Visible = false"#,
    ),
    (
        "ProgressBar.Bind",
        r#"local humanoid = game.Players.LocalPlayer.Character:WaitForChild("Avatar")
script.Parent.HealthBar:Bind(humanoid, "Health", "MaxHealth")"#,
    ),
    (
        "ProgressBar.Watch",
        r#"local coinCollected = game.SharedStorage.CoinCollected
local tracker = script.Parent.Coins:Watch(coinCollected.OnClientEvent, 10)
tracker.Completed:Connect(function()
	print("All coins found!")
end)"#,
    ),
    (
        "Lighting.TransitionToPreset",
        r#"local Lighting = game:GetService("Lighting")
-- A storm rolls in over half a minute, then clears.
Lighting:TransitionToPreset("Storm", 30)
task.wait(90)
Lighting:TransitionToPreset("Clear", 60)"#,
    ),
    (
        "World.Gravity",
        r#"world.Gravity = 30 -- low gravity, like the moon"#,
    ),
    (
        "World.CurrentCamera",
        r#"-- In a ClientScript.
local camera = world.CurrentCamera
camera.FieldOfView = 90"#,
    ),
    (
        "World.GetPartsInPart",
        r#"local zone = world.SafeZone
for _, part in world:GetPartsInPart(zone) do
	print(part.Name, "is in the safe zone")
end"#,
    ),
    (
        "RaycastParams.new",
        r#"local params = RaycastParams.new()
params.FilterDescendantsInstances = { world.Hero }
params.FilterType = Enum.RaycastFilterType.Exclude
local result = world:Raycast(world.Hero.Head.Position, Vector3.new(0, -50, 0), params)
if result then
	print("Standing on", result.Instance.Name)
end"#,
    ),
    (
        "Camera.WorldToScreenPoint",
        r#"-- In a ClientScript: where the treasure is on screen.
local camera = world.CurrentCamera
local point, visible = camera:WorldToScreenPoint(world.Treasure.Position)
if visible then
	print("The treasure is at", point.X, point.Y)
end"#,
    ),
    (
        "Label.Text",
        r#"local label = script.Parent
for seconds = 10, 0, -1 do
	label.Text = "Starting in " .. seconds
	task.wait(1)
end"#,
    ),
    (
        "TextInput.FocusLost",
        r#"local box = script.Parent
box.FocusLost:Connect(function(enterPressed)
	if enterPressed then
		print("You typed:", box.Text)
	end
end)"#,
    ),
    (
        "AnimationTrack.Stopped",
        r#"local animator = world.Hero.Avatar.Animator
local wave = animator:LoadAnimation(world.Hero.Wave)
wave.Stopped:Connect(function()
	print("Done waving")
end)
wave:Play()"#,
    ),
    (
        "InteractPrompt.HoldDuration",
        r#"local prompt = world.Chest.InteractPrompt
prompt.ActionText = "Open"
prompt.HoldDuration = 1.5 -- hold the key for a second and a half
prompt.Triggered:Connect(function(player)
	print(player.Name, "opened the chest")
end)"#,
    ),
    (
        "Tool.Activated",
        r#"local tool = script.Parent
tool.Activated:Connect(function()
	print("Swing!")
end)"#,
    ),
    (
        "SaveService.SetPlayerData",
        r#"local SaveService = game:GetService("SaveService")
game:GetService("Players").PlayerRemoving:Connect(function(player)
	SaveService:SetPlayerData(player, "Coins", player:GetAttribute("Coins") or 0)
end)"#,
    ),
    (
        "DataService.GetTable",
        r#"local DataService = game:GetService("DataService")
local enemies = DataService:GetTable("Enemies")
local goblin = enemies:Get("Goblin")
print(goblin)"#,
    ),
    (
        "PhysicsService.CollisionGroupSetCollidable",
        r#"local PhysicsService = game:GetService("PhysicsService")
PhysicsService:RegisterCollisionGroup("Ghosts")
PhysicsService:CollisionGroupSetCollidable("Ghosts", "Ghosts", false)
world.GhostA.CollisionGroup = "Ghosts"
world.GhostB.CollisionGroup = "Ghosts""#,
    ),
    (
        "task.cancel",
        r#"local countdown = task.delay(10, function()
	print("Boom")
end)
world.DefuseButton.Touched:Once(function()
	task.cancel(countdown)
	print("Defused!")
end)"#,
    ),
    (
        "task.defer",
        r#"task.defer(function()
	print("Runs after this script finishes its first run")
end)
print("Runs first")"#,
    ),
    (
        "Climate.Sunset",
        r#"local climate = game.Lighting.Climate
climate.Sunset:Connect(function()
	world.StreetLamp.PointLight.Enabled = true
end)
climate.Sunrise:Connect(function()
	world.StreetLamp.PointLight.Enabled = false
end)"#,
    ),
    (
        "Climate.AtTime",
        r#"local climate = game.Lighting.Climate
climate:AtTime(18, function()
	print("Six o'clock: the shop closes")
	world.ShopDoor.Transparency = 0
end)"#,
    ),
    (
        "Climate.SeasonChanged",
        r#"local climate = game.Lighting.Climate
climate.SeasonChanged:Connect(function(season)
	if season == Enum.Season.Winter then
		world.Pond.Material = Enum.Material.Ice
	end
end)"#,
    ),
    (
        "Climate.GetDate",
        r#"local climate = game.Lighting.Climate
local date = climate:GetDate()
print(date.Text) -- Summer 3, Year 1, 18:30
if date.Season == Enum.Season.Summer and date.Hour >= 18 then
	print("A long summer evening")
end"#,
    ),
    (
        "Weather.ApplyPreset",
        r#"local weather = game.Lighting.Weather
weather:ApplyPreset("Storm", 20)
task.wait(120)
weather:ApplyPreset("Wet After Rain")"#,
    ),
    (
        "Weather.GetWeatherAt",
        r#"local weather = game.Lighting.Weather
local here = weather:GetWeatherAt(world.Campfire.Position)
if here.Rain > 0.5 and not here.Sheltered then
	world.Campfire.Fire.Enabled = false
end"#,
    ),
    (
        "Weather.Precipitation",
        r#"local weather = game.Lighting.Weather
weather.Precipitation = Enum.Precipitation.Snow
weather.Intensity = 0.6
weather.SnowCover = 0.8"#,
    ),
    (
        "WeatherVolume.Wetness",
        r#"-- A porch that stays dry and bare whatever the sky does.
local porch = Instance.new("WeatherVolume")
porch.Size = Vector3.new(12, 8, 6)
porch.Position = world.House.Porch.Position
porch.Wetness = 0
porch.Snow = 0
porch.Parent = world"#,
    ),
    (
        "Clouds.Cover",
        r#"local clouds = game.Lighting.Clouds
-- Cloud over through the afternoon.
for cover = clouds.Cover, 0.9, 0.05 do
	clouds.Cover = cover
	task.wait(10)
end"#,
    ),
    (
        "Atmosphere.Haze",
        r#"local atmosphere = game.Lighting.Atmosphere
atmosphere.Haze = 2
atmosphere.Density = 0.4"#,
    ),
    (
        "Terrain.GetHeightAt",
        r#"local ground = world.Terrain
local spot = Vector3.new(40, 0, -25)
local height = ground:GetHeightAt(spot)
if height then
	world.Chest:PivotTo(Transform.new(spot.X, height + 1, spot.Z))
end"#,
    ),
    (
        "Terrain.GetMaterialAt",
        r#"local ground = world.Terrain
local root = script.Parent:WaitForChild("HumanoidRootPart")
local layer = ground:GetMaterialAt(root.Position)
if layer and layer.Name == "Sand" then
	print("Footsteps on sand")
end"#,
    ),
    (
        "Terrain.IsUnderwater",
        r#"local ground = world.Terrain
local head = script.Parent:WaitForChild("Head")
while true do
	head.Parent.Avatar.WalkSpeed = if ground:IsUnderwater(head.Position) then 8 else 16
	task.wait(0.25)
end"#,
    ),
    (
        "Terrain.Lower",
        r#"-- A crater where the meteor lands.
local ground = world.Terrain
local at = world.Meteor.Position
ground:Lower(at, 12, 4)
ground:PaintMaterial(at, 10, "Rock")
ground:RemoveFoliage(at, 14)"#,
    ),
    (
        "Terrain.AddFoliage",
        r#"local ground = world.Terrain
for i = 1, 10 do
	local at = Vector3.new(math.random(-50, 50), 0, math.random(-50, 50))
	ground:AddFoliage("plant:Bush", at, { Yaw = math.random(0, 359), Scale = 1 + math.random() })
end"#,
    ),
    (
        "TerrainPath.Apply",
        r#"-- A road the player has unlocked.
world.NewRoad.Path:Apply()"#,
    ),
    (
        "Biome.MinHeight",
        r#"-- Raise the snow line as the season warms.
local snow = world.Terrain.Snowline
snow.MinHeight = snow.MinHeight + 10"#,
    ),
    (
        "ScatterRule.Density",
        r#"local flowers = world.Terrain.Flowers
flowers.Density = 0.8
flowers.Seed = 42"#,
    ),
    (
        "BuildingGenerator.Floors",
        r#"local tower = world.Tower
tower.Floors = 6
tower.Seed = math.random(1, 1000)"#,
    ),
    (
        "VariantSet.Activate",
        r#"local facade = game:GetService("DataLayerService").Facade
facade:Activate("Option B")
print(facade:GetActive().Name) -- Option B
facade:Activate(nil) -- back to how the house was built"#,
    ),
    (
        "FloorPlan.GetQuantities",
        r#"local takeoff = world.House:GetQuantities("m")
for _, room in takeoff.rooms do
    print(room.name, room.floorArea, "m²")
end
for _, line in takeoff.schedule do
    print(line.count, "×", line.type, line.width, "by", line.height)
end"#,
    ),
    (
        "FloorPlan.FindRoom",
        r#"local house = world.House
local character = game.Players.LocalPlayer.Character
local room = house:FindRoom(house:ToPlan(character:GetPivot().Position))
print(if room then "in the " .. room.Name else "outside")"#,
    ),
    (
        "FloorPlan.AddWalls",
        r#"local plan = Instance.new("FloorPlan")
plan.Parent = world
local walls = plan:AddWalls({
	Vector2.new(0, 0), Vector2.new(20, 0), Vector2.new(20, 16), Vector2.new(0, 16),
}, true)
plan:AddOpening(walls[1], "French Doors", 10)
local room = Instance.new("PlanRoom")
room.Point = Vector2.new(10, 8)
room.Parent = plan"#,
    ),
    (
        "Sketch.Extrude",
        r#"local sketch = Instance.new("Sketch")
sketch.Position = Vector3.new(0, 1, 0)
sketch.Parent = world
sketch:AddRectangle(Vector2.new(0, 0), Vector2.new(8, 6), 1)
sketch:AddCircle(Vector2.new(0, 0), 1.5) -- a hole through the plate
local plate = sketch:Extrude(0.5)
plate.Material = Enum.Material.Metal"#,
    ),
    (
        "Sketch.AddHole",
        r#"local sketch = Instance.new("Sketch")
sketch.Position = Vector3.new(0, 1, 0)
sketch.Parent = world
sketch:AddRectangle(Vector2.new(0, 0), Vector2.new(8, 6))
local plate = sketch:Extrude(-0.5) -- down from the sketch
for _, x in { -3, 3 } do
	local hole = sketch:AddHole(Vector2.new(x, 0), 0.4, 1)
	hole.HoleType = Enum.SketchHoleType.Countersink
	hole.HeadDiameter = 0.8
end
-- A Cut pushes all of its sketch's shapes, so a pocket gets a sketch of its own.
local pocket = Instance.new("Sketch")
pocket.Position = Vector3.new(0, 1, 0)
pocket.Parent = world
pocket:AddSlot(Vector2.new(0, 2), 3, 0.6)
local cut = pocket:Extrude(-0.25)
cut.Operation = Enum.ExtrudeOperation.Cut"#,
    ),
    (
        "Sketch.Sweep",
        r#"-- A handrail along a Spline whose points run up a stair and round a landing.
local rail = Instance.new("Sketch")
rail.Parent = world
rail:AddMoulding("HandrailOgee")
local sweep = rail:Sweep(world.StairRail)
sweep.Joins = Enum.SweepJoins.Round
sweep.JoinRadius = 0.5
sweep.Material = Enum.Material.Wood"#,
    ),
    (
        "Sketch.Revolve",
        r#"-- A column: a strip beside the sketch's Y axis, turned all the way round.
local column = Instance.new("Sketch")
column.Orientation = Vector3.new(-90, 0, 0) -- stand the plane up, its Y axis vertical
column.Parent = world
column:AddRectangle(Vector2.new(0.4, 5), Vector2.new(0.8, 10))
local turned = column:Revolve("Y")
turned.Material = Enum.Material.Marble"#,
    ),
    (
        "Sketch.Loft",
        r#"local base = Instance.new("Sketch")
base.Parent = world
base:AddRectangle(Vector2.new(0, 0), Vector2.new(4, 4))
local top = Instance.new("Sketch")
top.Position = Vector3.new(0, 6, 0)
top.Parent = world
top:AddCircle(Vector2.new(0, 0), 1)
base:Loft(top)"#,
    ),
    (
        "Spline.GetPositionAt",
        r#"local track = world.Track
local cart = world.Cart
for t = 0, 1, 0.01 do
	cart.Position = track:GetPositionAt(t)
	task.wait()
end"#,
    ),
    (
        "FaceControls.SetExpression",
        r#"local face = world.Guide.Head.FaceControls
face:SetExpression("Happy", 1, 0.3)
task.wait(2)
face:ClearExpression("Happy")"#,
    ),
    (
        "Sequence.Play",
        r#"local intro = world.Intro
intro:Play()
intro.Completed:Wait()
print("The intro finished")"#,
    ),
    (
        "NetworkService.Host",
        r#"local network = game:GetService("NetworkService")
network:Host(47800, "secret")"#,
    ),
    (
        "ShieldService.AllowMovement",
        r#"-- In a Script: a jetpack lets its wearer fly fast for 3 seconds.
local Shield = game:GetService("ShieldService")
local function onJetpack(player)
	Shield:AllowMovement(player, { Speed = 40, Fly = true }, 3)
end
game.SharedStorage.UseJetpack.OnServerEvent:Connect(onJetpack)"#,
    ),
    (
        "ShieldService.ActionTaken",
        r#"local Shield = game:GetService("ShieldService")
Shield.ActionTaken:Connect(function(player, action, reason, decidedBy)
	print(player.Name, action, reason, decidedBy)
end)
Shield.PlayerFlagged:Connect(function(player, reason, rule)
	if Shield:GetRiskScore(player) > 10 then
		Shield:Restrict(player, "Network", 60, "kept breaking " .. rule)
	end
end)"#,
    ),
    (
        "UserGameSettings.GraphicsQuality",
        r#"-- In a ClientScript: this player's own graphics.
local settings = game:GetService("UserGameSettings")
settings.GraphicsQuality = Enum.GraphicsQuality.High
settings.ShadowLOD = true"#,
    ),
    (
        "XRService.GetHandTransform",
        r#"-- In a ClientScript: a ball that follows the right hand in VR.
local XR = game:GetService("XRService")
local ball = World:WaitForChild("Ball")
game:GetService("RunService").Update:Connect(function()
	local hand = XR:GetHandTransform(Enum.XRHand.Right)
	if hand then
		ball.Transform = hand
	end
end)"#,
    ),
    (
        "XRService.Vibrate",
        r#"-- In a ClientScript: a short buzz in the hand that picked something up.
local XR = game:GetService("XRService")
XR:Vibrate(Enum.XRHand.Right, 0.5, 0.1)"#,
    ),
    (
        "XRService.Teleported",
        r#"-- In a ClientScript: after each teleport, say where the player stands.
local XR = game:GetService("XRService")
XR.Teleported:Connect(function(position)
	print("Now standing at", position)
end)"#,
    ),
    (
        "XRService.Pinched",
        r#"-- In a ClientScript: a pinch with either hand (bare, or a trigger pull)
-- drops a marker where that hand points.
local XR = game:GetService("XRService")
XR.Pinched:Connect(function(hand)
	local aim = XR:GetAimTransform(hand)
	if aim then
		print(hand.Name, "pinched, pointing along", aim.LookVector)
	end
end)"#,
    ),
    (
        "XRService.GetPinch",
        r#"-- In a ClientScript: grow a ball in the right hand as it pinches.
local XR = game:GetService("XRService")
local ball = World:WaitForChild("Ball")
game:GetService("RunService").Update:Connect(function()
	local pinch = XR:GetPinch(Enum.XRHand.Right)
	ball.Size = Vector3.one * (0.5 + pinch)
end)"#,
    ),
    (
        "XRService.MoveMode",
        r#"-- In a ClientScript: start this game on smooth movement, turning smoothly.
local XR = game:GetService("XRService")
if XR.Enabled then
	XR.MoveMode = Enum.XRMoveMode.Smooth
	XR.TurnMode = Enum.XRTurnMode.Smooth
end"#,
    ),
    (
        "DataLayerService.SetLayerActive",
        r#"local layers = game:GetService("DataLayerService")
layers:SetLayerActive("Night", true)
layers:SetLayerActive("Day", false)"#,
    ),
    (
        "Animator.SetTrajectory",
        r#"local animator = script.Parent.Avatar.Animator
local root = script.Parent.HumanoidRootPart
game:GetService("RunService").Update:Connect(function()
	animator:SetTrajectory(root.AssemblyLinearVelocity, root.Transform.LookVector)
end)"#,
    ),
];

/// Every example, as `(qualified name, Luau)`, for tests that check them
/// further (the editor lints each against the API).
pub fn api_examples() -> &'static [(&'static str, &'static str)] {
    EXAMPLES
}

/// The example for the entry called `qualified` (`Instance.FindFirstChild`),
/// if it has one.
pub fn api_example(qualified: &str) -> Option<&'static str> {
    EXAMPLES
        .iter()
        .find(|(name, _)| *name == qualified)
        .map(|(_, code)| *code)
}
