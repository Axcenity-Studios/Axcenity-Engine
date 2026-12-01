-- The blaster on this device: clicking (Primary) sends a shot along the
-- camera's view to Blaster.server.lua, Reload (R) fills it up again, and
-- the HUD shows the ammo and how many targets are down.
local Players = game:GetService("Players")
local SharedStorage = game:GetService("SharedStorage")
local InputService = game:GetService("InputService")

local LocalGui = require(SharedStorage:WaitForChild("LocalGui"))
local remote = SharedStorage:WaitForChild("Blaster")
local hud = LocalGui.claim("Hud")
local player = Players.LocalPlayer
local camera = world.CurrentCamera

local blaster = world:WaitForChild("Character"):WaitForChild("Inventory"):WaitForChild("Blaster")

local function showAmmo()
	hud.Ammo.Text = blaster:GetAttribute("Ammo") .. " / " .. blaster:GetAttribute("ClipSize")
end
blaster:GetAttributeChangedSignal("Ammo"):Connect(showAmmo)
showAmmo()

local function showScore()
	hud.Score.Text = "Targets down: " .. (player:GetAttribute("TargetsDown") or 0)
end
player:GetAttributeChangedSignal("TargetsDown"):Connect(showScore)
showScore()

blaster.Activated:Connect(function()
	remote:FireServer("Fire", camera.Transform.Position, camera.Transform.LookVector)
end)

InputService.InputBegan:Connect(function(_input, gameProcessedEvent)
	if not gameProcessedEvent and InputService:IsActionPressed("Reload") then
		remote:FireServer("Reload")
	end
end)
