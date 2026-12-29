-- The HUD on this device: your health, the opponent's, the score and what
-- just happened (the Opponent script keeps the score on the World). The
-- controls fade away once you've thrown a few blows.
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local TweenService = game:GetService("TweenService")

-- How many blows you throw before the controls fade, and how slowly.
local BLOWS_BEFORE_FADING = 4
local FADE_SECONDS = 1.5

local hud = world:WaitForChild("Hud")
local player = Players.LocalPlayer

local function healthOf(character)
	local health = character and character:FindFirstChildWhichIsA("Health")
	return health and math.max(0, math.ceil(health.Health))
end

local thrown = 0
local wasAttacking = false
local faded = false

-- Counts your blows: each time your Fighter starts attacking.
local function countBlows()
	local fighter = player.Character and player.Character:FindFirstChildOfClass("Fighter")
	local attacking = fighter ~= nil and fighter.State == "Attacking"
	if attacking and not wasAttacking then
		thrown += 1
	end
	wasAttacking = attacking
	if thrown >= BLOWS_BEFORE_FADING and not faded then
		faded = true
		local fade = TweenInfo.new(FADE_SECONDS)
		TweenService:Create(hud.Controls, fade, { TextTransparency = 1, BackgroundTransparency = 1 }):Play()
	end
end

RunService.Update:Connect(function()
	countBlows()
	local mine = healthOf(player.Character)
	hud.Health.Text = if mine then "You " .. mine else "Respawning..."
	local theirs = healthOf(world:FindFirstChild("Opponent"))
	hud.Opponent.Text = if theirs then "Opponent " .. theirs else ""
	hud.Score.Text = "Rounds won " .. (world:GetAttribute("Won") or 0) .. ", lost " .. (world:GetAttribute("Lost") or 0)
	hud.Status.Text = world:GetAttribute("Status") or ""
end)
