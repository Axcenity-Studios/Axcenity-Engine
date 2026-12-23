-- A Script: parameters drive sketch solids while the game runs. Every
-- two seconds the planter grows wider and the fence gains a post, then
-- both go back. Setting an attribute is all it takes: the Formulas that
-- use it are worked out again on every device.

local planter = world.Planter
local fence = world.Fence
local wide = false
while true do
    task.wait(2)
    wide = not wide
    planter:SetAttribute("Width", if wide then 9 else 6)
    fence:SetAttribute("Posts", if wide then 11 else 9)
end
