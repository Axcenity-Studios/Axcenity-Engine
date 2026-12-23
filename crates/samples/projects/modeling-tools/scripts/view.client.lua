-- A ClientScript: the camera looks at a shed made with the Build tab's
-- Sketch group tools (docs/editor/sketches.md and transforms.md):
--   Shed: a block whose top was pulled up with Pull.
--   Window and Door: a rectangle drawn straight on the wall with
--     Rectangle, then Offset out 0.3 for the frame ring, which Pull
--     pulled out 0.2. The pane and the door leaf are the first rectangle
--     pulled out a little.
--   Roof: one Wedge, copied with Duplicate, moved back, and turned round
--     with Flip (Front to Back).
--   Fence: one Post, copied with Duplicate and dragged 2 along X, then
--     "x8" and Enter for the rest of the row.
--   Guides (Workspace > Guides): the dashed Fence Line was dragged out
--     from the shed's front edge with Guide, the two Path Edges come from
--     the front corners with Angle Guide at 45 degrees, and the Guide
--     Point marks the first post. Drawing snaps to them: try Line on the
--     ground along a Path Edge. They show only while editing.

local camera = world.CurrentCamera
camera.CameraType = Enum.CameraType.Scriptable
camera.Transform = Transform.lookAt(Vector3.new(-12, 9, -24), Vector3.new(0, 3, -2))
