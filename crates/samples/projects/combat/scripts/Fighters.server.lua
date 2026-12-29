-- Every player's character gets a Fighter: left click punches, holding it
-- throws a heavy blow, F holds up a guard. That's all a character needs
-- to fight (see the Fighter's page in the documentation).
local Players = game:GetService("Players")
local HttpService = game:GetService("HttpService")

-- The library's plain T-shirt, tinted: the two fighters wear different
-- colours, so you can tell them apart at a glance. A character without the
-- human base's library keeps what it wears.
local TOP, TOP_MATERIAL = "makehuman/t-shirt-basic-tucked", "TShirtBasicTucked"

local function dress(character, colour)
	for _, avatar in character:GetChildren() do
		local look = avatar:IsA("Humanoid") and avatar:GetAppliedDescription()
		if look then
			if pcall(function()
				look:SetItem("top", TOP)
			end) then
				local data = HttpService:JSONDecode(look.Data)
				for _, item in data.items or {} do
					if item.id == TOP then
						item.materials = { [TOP_MATERIAL] = { tint = colour } }
					end
				end
				look.Data = HttpService:JSONEncode(data)
				avatar:ApplyDescription(look)
			end
			return
		end
	end
end

local function arm(character)
	-- In blue, as your health is on the HUD (the opponent is in red).
	dress(character, "#4f86ff")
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
