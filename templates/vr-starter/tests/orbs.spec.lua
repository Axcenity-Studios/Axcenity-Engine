-- Game tests for the VR Starter, as it plays on a monitor (no headset in a
-- test): the orbs, the count and what XRService says outside a headset.
-- Run them from the editor's Tests panel (View > Panels > Tests), or with
-- `cargo run -p axcenity-testing -- <this project's folder>`.
describe("VR Starter", function()
	local player, character

	beforeEach(function()
		Test.step(0.2)
		player = game.Players:GetPlayers()[1]
		character = player.Character
	end)

	local function standAt(position)
		character:PivotTo(Transform.new(position + Vector3.new(0, 3, 0)))
		Test.step(0.3)
	end

	it("spawns the character on the spawn", function()
		local spawn = Test.find("Workspace.Spawn")
		local at = character:GetPivot().Position
		expect((at - spawn.Position).Magnitude).toBeLessThan(6)
	end)

	it("pops an orb you walk into, counts it and brings it back", function()
		local orb = Test.find("Workspace.Orbs.Left")
		expect(orb.Transparency).toBe(0)
		standAt(Vector3.new(-6, 0, 1))
		expect(orb.Transparency).toBe(1)
		expect(player.scoreboard.Orbs.Value).toBe(1)
		Test.wait(function()
			return Test.find("Workspace.Hud.Orbs").Text == "Orbs: 1"
		end)
		standAt(Vector3.new(0, 0, 12))
		Test.step(4.5)
		expect(orb.Transparency).toBe(0)
	end)

	it("slides one orb from side to side", function()
		local mover = Test.find("Workspace.Orbs.Mover")
		local before = mover.Position.X
		Test.step(2)
		expect(mover.Position.X).toBeGreaterThan(before + 1)
	end)

	it("keeps the headset's HUD away on a monitor", function()
		local hud = Test.find("Workspace.Hud")
		expect(hud.MoveMode.Visible).toBe(false)
		expect(hud.Teleports.Visible).toBe(false)
		expect(string.find(hud.Hint.Text, "Walk into", 1, true) ~= nil).toBe(true)
	end)
end)
