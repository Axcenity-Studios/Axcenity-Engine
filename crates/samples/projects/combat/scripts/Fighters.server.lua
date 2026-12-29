-- Every player's character gets a Fighter: left click punches, holding it
-- throws a heavy blow, F holds up a guard. That's all a character needs
-- to fight (see the Fighter's page in the documentation).
local Players = game:GetService("Players")

-- The two corners' looks: a blue T-shirt for you, red for the opponent, so
-- you can tell the fighters apart at a glance. They are in the World,
-- in the Looks folder.
local BLUE = world:WaitForChild("Looks"):WaitForChild("BlueCorner")

local function arm(character)
	-- A Humanoid whose RagdollOnDeath makes a knocked-out fighter fall.
	local humanoid = character:FindFirstChildOfClass("Humanoid")
	if not humanoid then
		humanoid = Instance.new("Humanoid")
		humanoid.RagdollOnDeath = true
		humanoid.Parent = character
	end
	humanoid:ApplyDescription(BLUE)
	if not character:FindFirstChildOfClass("Fighter") then
		local fighter = Instance.new("Fighter")
		fighter.Parent = character
	end
end

Players.PlayerAdded:Connect(function(player)
	player.CharacterAdded:Connect(arm)
	if player.Character then
		arm(player.Character)
	end
end)
for _, player in Players:GetPlayers() do
	player.CharacterAdded:Connect(arm)
	if player.Character then
		arm(player.Character)
	end
end
