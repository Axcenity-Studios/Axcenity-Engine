-- A ClientScript: the camera looks over solids made from sketches
-- (sketch modeling). Each Sketch is a flat plane with shapes on it, and
-- its Extrude pushes them into a solid that stays editable:
--   Planter: a rounded rectangle hollowed into a box open at the top
--     (ShellThickness), its bottom edge rounded (Edges Fillet). Its size
--     is worked out by Formulas from the Model's parameters (attributes
--     Width, Depth, Height, Wall).
--   Fence: one post patterned into a Row; the Posts and Gap parameters
--     set how many and how far apart. Its tops are bevelled (Chamfer).
--   Table Top: a round slab with a SketchHole patterned round a Circle.
--   Bench: an L-shaped Path held square by constraints (each point's
--     Lock and Length): drag a corner in the editor and the rest follow.
-- Select any of them in the editor and the Sketch panel edits it.

local camera = world.CurrentCamera
camera.CameraType = Enum.CameraType.Scriptable
camera.Transform = Transform.lookAt(Vector3.new(0, 14, -26), Vector3.new(0, 1, 0))
