-- Save and Load in the pause menu ask this Script, on the server, through
-- the NetworkFunction SharedStorage.SaveGame that it makes. In the arena
-- they keep only the player's own Kills and Deaths (ArenaStats.module.lua),
-- in their data on the server: loading the whole world would move every
-- other player too.
local SharedStorage = game:GetService("SharedStorage")
local stats = require(SharedStorage:WaitForChild("ArenaStats"))

local loaded = Instance.new("ScriptEvent")
loaded.Name = "GameLoaded"
loaded.Parent = SharedStorage

local saveGame = Instance.new("NetworkFunction")
saveGame.Name = "SaveGame"
saveGame.OnServerInvoke = function(player, action)
	if action == "Save" then
		stats.save(player)
		return "Saved your stats"
	elseif action == "Load" then
		if not stats.load(player) then
			return "Nothing saved yet"
		end
		loaded:Fire()
		return "Loaded your stats"
	end
	return "Unknown action " .. tostring(action)
end
saveGame.Parent = SharedStorage
