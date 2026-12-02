-- Feature expansion AE-01.2: items in one place. The items are rows of the
-- project's items tables (assets/data/gear and potions); the hero's
-- Backpack and the chest's Loot are ItemContainers that start with their
-- StartingItems. E at the chest takes everything, H drinks a potion and G
-- equips the gear in the Backpack: the sword adds 5 Strength (its
-- Stat.Strength column) and is in the hero's hand (the Sword Tool in
-- ReplicatedStorage names it); the crown needs Level 5.
local Data = game:GetService("DataService")
local Items = game:GetService("ItemService")

local hero = world:WaitForChild("Hero")
local backpack = hero.Backpack
local equipment = hero.Equipment
local chest = world:WaitForChild("Chest")

local function say(text)
	print(text)
end

-- Take everything the Backpack has room for; what doesn't fit stays.
chest.Box.Loot.Triggered:Connect(function()
	for _, item in Items:GetItems(chest.Loot) do
		local ok, why = Items:Move(chest.Loot, backpack, item.Id)
		say(if ok then "Took " .. item.Item else why)
	end
end)

-- A potion heals by its Heals column, up to the hero's MaxHealth.
local drink = Data:CreateAbility("abilities", "Drink")
drink.Parent = hero
drink.Activated:Connect(function()
	local health = hero.Health
	if Items:Count(backpack, "potions:heal") == 0 then
		say("No potions left")
		return
	end
	Items:Take(backpack, "potions:heal")
	local heals = Data:GetTable("potions"):Get("heal").Heals
	health.Health = math.min(health.MaxHealth, health.Health + heals)
	say(string.format("Healed to %d", health.Health))
end)

-- Equip everything in the Backpack that has an EquipSlot; an item whose
-- Requires the hero doesn't meet says why and stays.
local gear = Data:CreateAbility("abilities", "Gear")
gear.Parent = hero
gear.Activated:Connect(function()
	for _, item in Items:GetItems(backpack) do
		local name, key = table.unpack(string.split(item.Item, ":"))
		local row = Data:GetTable(name):Get(key)
		if row and (row.EquipSlot or "") ~= "" then
			local ok, why = Items:Equip(backpack, equipment, item.Id)
			say(if ok then "Equipped " .. row.DisplayName else why)
		end
	end
end)

Items.Changed:Connect(function(container)
	if container == backpack then
		say(string.format("Backpack: %d items, weight %g", #Items:GetItems(backpack), Items:Weight(backpack)))
	end
end)
