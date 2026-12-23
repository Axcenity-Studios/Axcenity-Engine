-- Click the red lever to switch the shutter's power. It only moves while
-- the power is on: switch it off half way and it stops there.
local shutter = world.Shutter.Mechanism
local lever = world.Lever

lever.ClickDetector.MouseClick:Connect(function(player)
	shutter.IsPowered = not shutter.IsPowered
	lever.Color = if shutter.IsPowered then Color3.new(0.2, 0.8, 0.3) else Color3.new(0.85, 0.2, 0.15)
	if shutter.IsPowered then
		shutter:Toggle()
	end
end)

-- The hatch tells whoever tries it without the key.
world.Hatch.Mechanism.Denied:Connect(function(player, why)
	print(player.Name, "can't open the hatch:", why)
end)

-- Every mechanism says when it opens and closes.
for _, mechanism in world:GetDescendants() do
	if mechanism:IsA("Mechanism") then
		mechanism.StateChanged:Connect(function(state)
			print(mechanism.Parent.Name, state)
		end)
	end
end
