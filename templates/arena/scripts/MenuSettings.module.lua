-- START HERE to change the game menu. Everything shared-template options
-- allow is listed in the shared MenuSettings (Title, Actions, the parts to
-- leave out); the menu is the GameMenu ScreenGui and menu.css. Save and
-- Load are GameSaves.server.lua, which here keeps only your stats.
return {
	Title = "Multiplayer Arena",
	Actions = { "Jump", "Run", "Primary" },
	Slot = 1,
}
