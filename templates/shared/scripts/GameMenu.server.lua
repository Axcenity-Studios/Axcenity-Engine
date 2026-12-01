-- The game menu's Reset character, on the server: it fires the
-- NetworkEvent SharedStorage.ResetCharacter that this Script makes,
-- and the player gets a new character at a spawn point. Turn the button
-- off with ResetCharacter = false in MenuSettings.module.lua.
local SharedStorage = game:GetService("SharedStorage")

local reset = Instance.new("NetworkEvent")
reset.Name = "ResetCharacter"
reset.OnServerEvent:Connect(function(player)
	player:LoadCharacter()
end)
reset.Parent = SharedStorage
