-- The Dummy stands idle, then every few seconds is knocked over backward
-- by a push on its head, lies there, and gets up again: its Ragdoll's
-- capsules take over its skeleton while Enabled is true, and BlendTime
-- blends it back to its Animator's idle once it's false.

local dummy = world.Dummy
local ragdoll = dummy.Ragdoll

-- How hard the head is pushed: the head weighs about 0.1 (its capsule's
-- volume at a density of 1), so this sends it back at about 20 units a
-- second.
local PUSH = 2

while true do
    task.wait(2)
    ragdoll.Enabled = true
    -- The default humanoid's front is its file's +Z, so the Dummy faces
    -- away from its LookVector and the push goes along it.
    ragdoll:ApplyImpulse("Head", dummy.Transform.LookVector * PUSH)
    task.wait(3)
    ragdoll.Enabled = false
end
