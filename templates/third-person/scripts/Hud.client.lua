-- The HUD on this device: how many coins you have, from your scoreboard.
local Players = game:GetService("Players")
local SharedStorage = game:GetService("SharedStorage")

local LocalGui = require(SharedStorage:WaitForChild("LocalGui"))
local hud = LocalGui.claim("Hud")
local coins = Players.LocalPlayer:WaitForChild("scoreboard"):WaitForChild("Coins")

local function show()
	hud.Coins.Text = "Coins: " .. coins.Value
end
coins.Changed:Connect(show)
show()
