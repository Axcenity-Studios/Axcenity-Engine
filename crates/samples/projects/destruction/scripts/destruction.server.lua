-- The glass pane has a Fracture: Generate (in its Properties) cut it into
-- 30 pieces, saved in assets/models/GlassPane.fracture.glb. Anything that
-- hits it faster than the Fracture's Threshold shatters it.
local fracture = world.GlassPane.Fracture
fracture.Shattered:Connect(function()
	print("the pane shattered into " .. #world.GlassPanePieces:GetChildren() .. " pieces")
end)

-- The shelf's weld breaks past its BreakForce: the light crate on it is
-- fine, the heavy metal one isn't.
local bracket = world.Shelf.Bracket
bracket.Broken:Connect(function()
	print("the shelf broke")
end)

task.wait(1)
local crate = world.Crate
crate.Anchored = false
crate.AssemblyLinearVelocity = Vector3.new(0, 4, -80)
print("threw the crate")

task.wait(2)
world.HeavyCrate.Anchored = false
print("dropped the heavy crate")

-- The brick wall's Fracture is Progressive: each hit knocks out only the
-- pieces near it, and what no longer stands on the floor falls as one
-- welded chunk. Generate also saved which pieces touch, beside the pieces.
local wallFracture = world.BrickWall.Fracture
wallFracture.Shattered:Connect(function()
	print("the brick wall cracked")
end)

task.wait(1)
wallFracture:Damage(Vector3.new(-24, 6.5, 0.5), 1500)
print("hit the brick wall high on the left")

task.wait(1)
wallFracture:Damage(Vector3.new(-17, 0.5, 0.5), 1500)
print("hit the brick wall low on the right")
