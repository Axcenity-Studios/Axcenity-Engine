-- Game tests for mechanisms: run them from the editor's Tests panel, or
-- with `cargo run -p axcenity-testing -- crates/samples/projects/mechanisms`.

local function waitOpenness(mechanism, value)
	return Test.wait(function()
		return math.abs(mechanism.Openness - value) < 1e-3
	end)
end

describe("The door", function()
	it("swings open on its left edge and closes itself after four seconds", function()
		local door = Test.find("Workspace.Door")
		local closed = door.Position
		expect(door.Mechanism:Open()).toBe(true)
		waitOpenness(door.Mechanism, 1)
		-- Turned 100 degrees around the edge at x = -3: its middle is now
		-- behind the wall's line.
		expect(door.Position.Z < -2).toBe(true)
		Test.wait(function()
			return not door.Mechanism.IsOpen
		end, 6)
		waitOpenness(door.Mechanism, 0)
		expect((door.Position - closed).Magnitude < 1e-3).toBe(true)
	end)
end)

describe("The cellar hatch", function()
	it("stays shut while locked, and opens once unlocked", function()
		local hatch = Test.find("Workspace.Hatch.Mechanism")
		expect(hatch.IsLocked).toBe(true)
		expect(hatch:Open()).toBe(false)
		Test.step(0.5)
		expect(hatch.Openness).toBe(0)
		hatch:Unlock()
		expect(hatch:Open()).toBe(true)
		waitOpenness(hatch, 1)
	end)
end)

describe("The shutter", function()
	it("only moves with the power on", function()
		local shutter = Test.find("Workspace.Shutter.Mechanism")
		expect(shutter:Open()).toBe(false)
		shutter.IsPowered = true
		expect(shutter:Open()).toBe(true)
		Test.step(1)
		shutter.IsPowered = false
		local stopped = shutter.Openness
		expect(stopped > 0 and stopped < 1).toBe(true)
		Test.step(1)
		expect(shutter.Openness).toBe(stopped)
	end)
end)

describe("The drawer", function()
	it("slides out of the cabinet's front", function()
		local drawer = Test.find("Workspace.Drawer")
		local z = drawer.DrawerFront.Position.Z
		drawer.Mechanism:Toggle()
		waitOpenness(drawer.Mechanism, 1)
		expect(math.abs(drawer.DrawerFront.Position.Z - (z - 1.8)) < 1e-3).toBe(true)
	end)
end)
