-- The crate on the diving tower drops into the pool every few seconds.
-- Anything that crosses the water's surface fast enough splashes, and
-- Wood floats, so it bobs up and drifts until it's lifted back up.

local crate = world.DiveCrate
local start = crate.Position

while true do
    task.wait(2)
    crate.Anchored = false
    task.wait(6)
    -- Anchored again, it stays where it's put: back on the tower.
    crate.Anchored = true
    crate.Position = start
end
