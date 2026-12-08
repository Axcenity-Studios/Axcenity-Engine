-- The orbs, on the server: who popped which, and the count each player
-- has. An orb pops when a player on a monitor walks into it, or when
-- VR.client.lua says a player in a headset touched it with a hand. It
-- comes back a few seconds later. MovingOrb.server.blocks.json slides one
-- of them from side to side.
--
-- The headset is on the player's side, so the server only knows what
-- VR.client.lua tells it: whether its player is in one (InHeadset) and
-- which orb a hand reached (OrbTouched).
local Players = game:GetService("Players")
local SharedStorage = game:GetService("SharedStorage")
local RunService = game:GetService("RunService")

local WALK_INTO = 3 -- how near a character's middle pops an orb
local ARM_REACH = 9 -- a hand is never further than this from its body
local HAND_TOUCH = 1.5 -- how near a hand must be to the orb it says it touched
local BACK_AFTER = 4 -- seconds until a popped orb comes back

local touched = SharedStorage:WaitForChild("OrbTouched")
local inHeadset = {} -- by player: they pop orbs with their hands
SharedStorage:WaitForChild("InHeadset").OnServerEvent:Connect(function(player, wearing)
	inHeadset[player] = wearing == true
end)
Players.PlayerRemoving:Connect(function(player)
	inHeadset[player] = nil
end)

-- The leaderboard (Tab) and the HUD show scoreboard.Orbs.
Players.PlayerAdded:Connect(function(player)
	local stats = Instance.new("Folder")
	stats.Name = "scoreboard"
	local orbs = Instance.new("IntValue")
	orbs.Name = "Orbs"
	orbs.Parent = stats
	stats.Parent = player
end)

local function pop(player, orb)
	if orb.Transparency >= 1 then
		return
	end
	orb.Transparency = 1
	local stats = player:FindFirstChild("scoreboard")
	if stats then
		stats.Orbs.Value = stats.Orbs.Value + 1
	end
	task.spawn(function()
		task.wait(BACK_AFTER)
		orb.Transparency = 0
	end)
end

-- A hand in a headset: believed only if it is where a hand can be.
touched.OnServerEvent:Connect(function(player, orb, hand)
	local character = player.Character
	if typeof(hand) ~= "Vector3" or typeof(orb) ~= "Instance" or not character then
		return
	end
	if orb.Parent ~= world.Orbs then
		return
	end
	local body = character:GetPivot().Position
	if (hand - body).Magnitude < ARM_REACH and (hand - orb.Position).Magnitude < HAND_TOUCH then
		pop(player, orb)
	end
end)

-- On a monitor: walk into one.
RunService.Update:Connect(function()
	for _, player in Players:GetPlayers() do
		local character = player.Character
		if inHeadset[player] or not character or not character.Parent then
			continue
		end
		local at = character:GetPivot().Position
		for _, orb in world.Orbs:GetChildren() do
			if orb.Transparency < 1 and (orb.Position - at).Magnitude < WALK_INTO then
				pop(player, orb)
			end
		end
	end
end)
