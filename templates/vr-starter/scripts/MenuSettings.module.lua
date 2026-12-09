-- START HERE to change the game menu: its title, the actions players can
-- rebind (names from File > Input...), the save slot that Save and Load
-- use, and the parts to leave out (see the shared template's list). The
-- menu is the GameMenu Screen (a prefab, assets/prefabs/GameMenu.prefab.json)
-- and menu.css. In a headset its Settings card has a VR page.
return {
	Title = "VR Starter",
	Actions = { "Jump", "Run", "Crouch" },
	Slot = 1,
}
