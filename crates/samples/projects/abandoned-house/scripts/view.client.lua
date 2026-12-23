-- A ClientScript: the camera looks at an abandoned house in the snow. The
-- house is a FloorPlan with Breakable on, so its glass, door leaves and
-- railings can break in Play. The Weathering inside the plan ages
-- everything in it: moss and damp creep up from the ground, the paint
-- peels, metal rusts and grime gathers in the corners. Lighting's Weather
-- has snow lying and icicles hanging from the eaves.

local camera = world.CurrentCamera
camera.CameraType = Enum.CameraType.Scriptable
camera.Transform = Transform.lookAt(Vector3.new(8, 9, -40), Vector3.new(0, 4, -6))
