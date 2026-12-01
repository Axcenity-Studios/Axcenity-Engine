-- Click to move: a click (Primary) on the ground sends the point under the
-- mouse to Hero.server.lua, and a ring marks it. The camera looks down on
-- the hero from CAMERA_OFFSET; change that for a closer or steeper view.
local Players = game:GetService("Players")
local SharedStorage = game:GetService("SharedStorage")
local RunService = game:GetService("RunService")
local InputService = game:GetService("InputService")

local CAMERA_OFFSET = Vector3.new(0, 44, 22)

local moveTo = SharedStorage:WaitForChild("MoveTo")
local hero = world:WaitForChild("Hero")
local body = hero:WaitForChild("Body")
local camera = world.CurrentCamera
local mouse = Players.LocalPlayer:GetMouse()

camera.CameraType = Enum.CameraType.Scriptable
RunService.BeforeRender:Connect(function()
	camera.Transform = Transform.lookAt(body.Position + CAMERA_OFFSET, body.Position)
end)

local marker = Instance.new("Part")
marker.Name = "MoveMarker"
marker.Shape = Enum.PartType.Cylinder
marker.Size = Vector3.new(0.2, 3, 3)
marker.Orientation = Vector3.new(0, 0, 90)
marker.Color = Color.fromRGB(255, 255, 255)
marker.Material = Enum.Material.Neon
marker.Anchored = true
marker.CanCollide = false
marker.CanQuery = false
marker.CastShadow = false
marker.Transparency = 1
marker.Parent = world

InputService.InputBegan:Connect(function(_input, gameProcessedEvent)
	if gameProcessedEvent or not InputService:IsActionPressed("Primary") then
		return
	end
	if not mouse.Target then
		return
	end
	local point = mouse.Hit.Position
	moveTo:FireServer(point)
	marker.Position = point + Vector3.new(0, 0.15, 0)
	marker.Transparency = 0.3
end)
