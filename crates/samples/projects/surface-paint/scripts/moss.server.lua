-- Surface paint: the free-standing wall is plaster (its own look) with
-- brick and moss painted on it, and the house's front wall has moss
-- along its foot, painted with the editor's Paint Surfaces brush
-- (Create > Build > Paint Surfaces). Inside, the room's Paint Walls
-- colour lies under anything brushed on. The Weathering ages each painted
-- layer by its own material.
--
-- This script grows the moss along the wall's foot a little at a time,
-- with SurfacePaint:PaintAt (a world position, a radius, a layer and a
-- strength).
local wall = world.Wall
local paint = wall.SurfacePaint
local random = Random.new(7)

for _ = 1, 30 do
	task.wait(1)
	local x = random:NextNumber(-3.8, 3.8)
	local up = random:NextNumber(-1.9, -1.2)
	paint:PaintAt(wall.Position + Vector3.new(x, up, -0.25), random:NextNumber(0.3, 0.6), paint.Moss, 0.4)
end
