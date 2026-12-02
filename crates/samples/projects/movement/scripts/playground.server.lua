-- Movement Playground: stand on a coloured pad to move the way that
-- movement preset does (Classic, Realistic, Arcade, Platformer or
-- Shooter). Each lane's runner shows its preset doing one thing: up a
-- ladder, onto a box, over a thin wall, pushing crates across ice, and
-- sliding down a slope too steep to stand on (beside a Classic one,
-- which stands still there).

local controller = world.Character.ThirdPersonController
local body = world.Character.Body
local presets = { "Classic", "Realistic", "Arcade", "Platformer", "Shooter" }

local function standing_on(pad)
	local here = body.Position - pad.Position
	return math.abs(here.X) < pad.Size.X / 2 and math.abs(here.Z) < pad.Size.Z / 2
		and here.Y > 0 and here.Y < body.Size.Y
end

game:GetService("RunService").Heartbeat:Connect(function()
	for _, name in presets do
		if controller.MovementPreset ~= name and standing_on(world["Pad" .. name]) then
			controller.MovementPreset = name
			print("Movement preset: " .. name)
		end
	end
end)
