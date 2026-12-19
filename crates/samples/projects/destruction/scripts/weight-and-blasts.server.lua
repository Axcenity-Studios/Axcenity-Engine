-- Things that break on their own (destruction D1-D3).
--
-- The plank's Fracture has a LoadStrength: each step physics works out
-- what every piece carries (its own weight, what rests on it, wheels and
-- characters) and breaks the plank where that is more than it holds. The
-- light crate rests on it fine; the metal one dropped at 6 s snaps it,
-- first at its WeakSpot (an Attachment in the Fracture). Variation makes
-- the crack a little different on every plank.
local plank = world.Plank.Fracture
plank.Shattered:Connect(function()
	print("the plank snapped under the weight")
end)

-- The brick wall and the window just have Fractures: a blast breaks what
-- it reaches, throws the pieces away from it, and pushes loose things.
world.BlastWall.Fracture.Shattered:Connect(function()
	print("the blast blew a hole in the wall")
end)
world.BlastWindow.Fracture.Shattered:Connect(function()
	print("the blast shattered the window")
end)

task.wait(6)
world.AnvilCrate.Anchored = false
print("dropped the metal crate on the plank")

task.wait(2)
local bomb = world.Bomb
local where = bomb.Position
bomb:Destroy()
world:Blast(where, 5, 8000)
print("the bomb went off")
