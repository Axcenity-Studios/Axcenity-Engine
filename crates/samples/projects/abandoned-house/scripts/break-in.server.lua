-- A ServerScript: a few seconds into Play, a blast goes off in front of the
-- house. The front windows shatter and the front door comes off its
-- hinges; the walls stand, as only the plan's glass, doors and railings
-- are breakable. What broke stays broken for every player until Play
-- stops: the plan remembers it and doesn't make it again.

task.wait(4)
local house = world.House
-- In front of the front wall, between the door and the first window.
local front = house.Position + Vector3.new(12, 3, -2)
world:Blast(front, 9, 6000)
