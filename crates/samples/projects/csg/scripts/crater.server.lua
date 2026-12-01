-- The Doorway is a UnionOperation: the editor's Union joined the Wall and
-- the negated Door (pink while it was negative), cutting the doorway out.
-- Its CollisionFidelity is PreciseConvexDecomposition, so characters walk
-- through the doorway. Separate (Shape > Combine) gives the parts back.

-- At runtime, SubtractAsync scoops the ball out of the ground in the
-- background; the script waits for the result.
local ground = world.Ground
local scoop = world.Scoop
local crater = ground:SubtractAsync({ scoop }, {
	CollisionFidelity = Enum.CollisionFidelity.PreciseConvexDecomposition,
})
crater.Name = "Crater"
crater.Parent = world
ground:Destroy()
scoop:Destroy()
print("made the crater")

-- The marble drops in and rolls to the bottom.
world.Marble.Anchored = false
