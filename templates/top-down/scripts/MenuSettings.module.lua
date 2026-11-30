-- START HERE to change the game menu: its title, the actions players can
-- rebind (names from File > Input...), the save slot that Save and Load
-- use, and the parts to leave out (see the shared template's list). The
-- menu is the GameMenu ScreenGui (a prefab, assets/prefabs/GameMenu.prefab.json)
-- and menu.css.
return {
	Title = "Top Down",
	Actions = { "Jump", "Run", "Crouch", "Interact" },
	Slot = 1,
	-- The Hero is placed in the world and moved by clicks, so there's no
	-- new character to reset to.
	ResetCharacter = false,
}
