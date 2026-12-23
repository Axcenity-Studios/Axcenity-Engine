-- START HERE to change the game menu (Menu: Escape, or Start on a
-- controller). The menu itself is the GameMenu Screen: open it in the UI
-- Designer (it's a prefab, assets/prefabs/GameMenu.prefab.json) to move,
-- restyle or delete parts, and change its colours in menu.css. Its
-- ClientScript is GameMenu.client.lua.
return {
	-- The name at the top of the menu.
	Title = "My Game",
	-- The actions players can rebind on the Controls page (names from
	-- File > Input...).
	Actions = { "Jump", "Run", "Crouch", "Interact" },
	-- The save slot that Save and Load use (GameSaves.server.lua).
	Slot = 1,
	-- Set any of these to false to leave that part out.
	MenuButton = true,
	SettingsButton = true,
	PlayersButton = true,
	-- Multiplayer: host, join by address, link or code, and find games on
	-- the local network (NetworkService). Off unless set to true.
	Multiplayer = false,
	SaveAndLoad = true,
	ResetCharacter = true,
	LeaveButton = true,
	GraphicsPage = true,
	SoundPage = true,
	ChatPage = true,
	ControlsPage = true,
	InterfacePage = true,
	-- Only shown to someone playing in a VR headset.
	VRPage = true,
}
