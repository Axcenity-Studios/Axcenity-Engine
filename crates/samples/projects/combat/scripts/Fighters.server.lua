-- Every player's character gets a Fighter: left click punches, holding it
-- throws a heavy blow, F holds up a guard. That's all a character needs
-- to fight (see the Fighter's page in the documentation).
local Players = game:GetService("Players")

local function arm(character)
	-- A Humanoid whose RagdollOnDeath makes a knocked-out fighter fall.
	if not character:FindFirstChildOfClass("Humanoid") then
		local humanoid = Instance.new("Humanoid")
		humanoid.RagdollOnDeath = true
		humanoid.Parent = character
	end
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
