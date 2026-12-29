-- The HUD on this device: your health, the opponent's, the score and what
-- just happened (the Opponent script keeps the score on the World).
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")

local hud = world:WaitForChild("Hud")
local player = Players.LocalPlayer

local function healthOf(character)
	local health = character and character:FindFirstChildWhichIsA("Health")
	return health and math.max(0, math.ceil(health.Health))
end

RunService.Update:Connect(function()
	local mine = healthOf(player.Character)
	hud.Health.Text = if mine then "You " .. mine else "Respawning..."
	local theirs = healthOf(world:FindFirstChild("Opponent"))
	hud.Opponent.Text = if theirs then "Opponent " .. theirs else ""
	hud.Score.Text = "Rounds won " .. (world:GetAttribute("Won") or 0) .. ", lost " .. (world:GetAttribute("Lost") or 0)
	hud.Status.Text = world:GetAttribute("Status") or ""
end)
