-- Feature expansion AE-01.1: the gameplay foundations in one place.
-- Everything here comes from the project's typed data tables
-- (assets/data): the Smite ability (kind abilities) needs Level 2 and no
-- Status tag (a condition), the effects (kind effects) change Strength as
-- stats, and the factions table says who Smite may hit. Q smites.
local Data = game:GetService("DataService")
local Factions = game:GetService("FactionService")

local hero = world:WaitForChild("Hero")

-- Effect templates, from the effects table.
local effects = Instance.new("Folder")
effects.Name = "Effects"
for _, key in Data:GetTable("effects"):Keys() do
	Data:CreateEffect("effects", key).Parent = effects
end
effects.Parent = game.SharedStorage

-- Smite hits every Model the hero's faction is Hostile to, for its Strength.
local smite = Data:CreateAbility("abilities", "Smite")
smite.Parent = hero
smite.Activated:Connect(function()
	for _, target in world:GetChildren() do
		local health = target:FindFirstChild("Health")
		if target ~= hero and health and Factions:GetRelation(hero, target) == "Hostile" then
			health:TakeDamage(hero:GetAttribute("Strength"), smite)
			print(string.format("Smite! %s has %d health", target.Name, health.Health))
		end
	end
end)

-- Touching the shrine blesses the hero, and takes the shrine's blessings
-- back after a while: RemoveEffectsFrom finds them by their Source.
world.Shrine.Touched:Connect(function(part)
	if part:IsDescendantOf(hero) then
		hero:ApplyEffect(effects.Blessing, world.Shrine)
	end
end)
