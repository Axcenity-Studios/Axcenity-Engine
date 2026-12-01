-- Save and Load in the pause menu ask this Script, on the server, through
-- the NetworkFunction SharedStorage.SaveGame that it makes. A slot keeps
-- the Workspace as it is, the player data (SaveService:SetPlayerData) and
-- the rebound keys. Slots are kept in your data for this game, never in the
-- project folder.
--
-- Other Scripts can listen to SharedStorage.GameLoaded (a
-- ScriptEvent) to put things back after a load, such as a HUD's numbers.
local SharedStorage = game:GetService("SharedStorage")
local SaveService = game:GetService("SaveService")
local settings = require(SharedStorage:WaitForChild("MenuSettings"))

local loaded = Instance.new("ScriptEvent")
loaded.Name = "GameLoaded"
loaded.Parent = SharedStorage

local saveGame = Instance.new("NetworkFunction")
saveGame.Name = "SaveGame"
saveGame.OnServerInvoke = function(_player, action)
	local slot = settings.Slot
	if action == "Save" then
		SaveService:SaveSlot(slot)
		return "Saved to slot " .. slot
	elseif action == "Load" then
		if not SaveService:HasSlot(slot) then
			return "Nothing saved yet"
		end
		SaveService:LoadSlot(slot)
		loaded:Fire()
		return "Loaded slot " .. slot
	end
	return "Unknown action " .. tostring(action)
end
saveGame.Parent = SharedStorage
