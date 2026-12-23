-- A ClientScript: the camera looks at the painted wall and the house
-- front from outside. Select a wall in the editor and Paint Surfaces
-- (Create > Build) brushes more layers onto it.
local camera = world.CurrentCamera
camera.CameraType = Enum.CameraType.Scriptable
camera.Transform = Transform.lookAt(Vector3.new(0, 5, -26), Vector3.new(0, 2, -7))
