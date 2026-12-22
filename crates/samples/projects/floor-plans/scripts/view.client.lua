-- A ClientScript: the camera looks down into a house drawn as a floor
-- plan (world building). The FloorPlan holds PlanWalls (lines between
-- corners: they join cleanly at corners, at the T where the hall wall
-- meets the front and back, and at the angled bay), PlanOpenings cut into
-- them (doors, windows and a plain arch) and PlanRooms, each laying the
-- floor of the space its walls close round its Point. A PlanStair climbs
-- to Level 2, a FloorPlan inside it, and Level 2's PlanRoof covers the
-- house: gable, with the east end walled up to the ridge. Select the plan
-- in the editor and its Floor Plan panel draws more walls, rooms and
-- openings, and switches the roof between flat, shed, gable and hip.

local camera = world.CurrentCamera
camera.CameraType = Enum.CameraType.Scriptable
camera.Transform = Transform.lookAt(Vector3.new(36, 40, -44), Vector3.new(0, 9, 0))
