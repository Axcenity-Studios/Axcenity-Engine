-- The review kit, on the server (engineering toolkit M9). It lets
-- whoever is reviewing the world, alone or hosted for a group on the
-- dedicated server, see the design options and switch between them, and
-- go and stand by a review pin. The panel itself is Review.client.lua.
--
-- It makes three things in SharedStorage:
--   ReviewOptions (a NetworkFunction): every VariantSet in
--     DataLayerService, with its Variants' names and the active one.
--     Clients can't read the Variants themselves: they stay on the server.
--   ReviewChoose (a NetworkEvent): switches a VariantSet to a Variant
--     (or back to how the world was built, with none), for everyone.
--   ReviewGoTo (a NetworkEvent): moves the player's character in front
--     of a pin, facing it.
local SharedStorage = game:GetService("SharedStorage")
local DataLayerService = game:GetService("DataLayerService")

-- How far in front of a pin, and how far below it, the character stands.
local STAND_BACK = 10
local STAND_BELOW = 3

local function variantSets()
	local sets = {}
	for _, set in DataLayerService:GetDescendants() do
		if set:IsA("VariantSet") then
			table.insert(sets, set)
		end
	end
	return sets
end

local options = Instance.new("NetworkFunction")
options.Name = "ReviewOptions"
options.OnServerInvoke = function(_player)
	local listed = {}
	for _, set in variantSets() do
		local names = {}
		for _, variant in set:GetChildren() do
			if variant:IsA("Variant") then
				table.insert(names, variant.Name)
			end
		end
		table.insert(listed, { name = set.Name, variants = names, active = set.ActiveVariant })
	end
	return listed
end
options.Parent = SharedStorage

local choose = Instance.new("NetworkEvent")
choose.Name = "ReviewChoose"
choose.OnServerEvent:Connect(function(_player, setName: string, variant: string?)
	for _, set in variantSets() do
		if set.Name == setName then
			set:Activate(variant)
		end
	end
end)
choose.Parent = SharedStorage

local goTo = Instance.new("NetworkEvent")
goTo.Name = "ReviewGoTo"
goTo.OnServerEvent:Connect(function(player, pin)
	local character = player.Character
	if not character or typeof(pin) ~= "Instance" or not pin:IsA("Annotation") then
		return
	end
	local at = pin.Position + Vector3.new(0, -STAND_BELOW, STAND_BACK)
	character:PivotTo(Transform.lookAt(at, Vector3.new(pin.Position.X, at.Y, pin.Position.Z)))
end)
goTo.Parent = SharedStorage
