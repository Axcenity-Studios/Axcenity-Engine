-- START HERE to change the game menu: its title, the actions players can
-- rebind (names from File > Input...), the save slot that Save and Load
-- use, and the parts to leave out (see the shared template's list). The
-- menu is the GameMenu ScreenGui (a prefab, assets/prefabs/GameMenu.prefab.json)
-- and menu.css.
return {
	Title = "First Person",
	Actions = { "Jump", "Run", "Crouch", "Primary", "Reload" },
	Slot = 1,
	-- The player's character here is the one placed in the world, so
	-- there's no new one to reset to.
	ResetCharacter = false,
}
