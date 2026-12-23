-- The Dummy stands idle, is knocked over backward by a push on its head,
-- lies there, gets up again, and flinches from a blow to the chest, over
-- and over: its Ragdoll's capsules take over its skeleton while Enabled is
-- true, and BlendTime blends it back to its Animator's idle once it's
-- false.

local dummy = world.Dummy
local ragdoll = dummy.Ragdoll

-- How hard the head is pushed. The Ragdoll's 16 bodies share the
-- character's weight as a person's body parts do: about 1.9 in all, the
-- head (with the neck) 0.15 of it. This sends the head back at about 30
-- units a second, and the rest follows through the neck.
local PUSH = 5

while true do
    task.wait(2)
    -- On, a Hit is a push. The default humanoid's front is its file's +Z,
    -- so the Dummy faces away from its LookVector and a blow along it lands
    -- from the front.
    ragdoll.Enabled = true
    ragdoll:Hit("Head", dummy.Transform.LookVector * PUSH)
    task.wait(3)
    ragdoll.Enabled = false
    -- Standing again (the ragdoll off), a Hit is a flinch: the chest jolts
    -- back and springs back to the idle.
    task.wait(1.5)
    ragdoll:Hit("UpperChest", dummy.Transform.LookVector * 3)
end
