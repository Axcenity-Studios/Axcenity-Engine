-- A Script. Nobody sits in the blue AutoCar: it drives itself down the
-- street in its right-hand lane and stops at the level crossing's stop
-- line while the crossing is closed, then goes on when the gates are up.
-- A train runs back and forth along the railway.
--
-- Every moving part of a level crossing (its gates and lamps) carries two
-- attributes a script can read: CrossingClosed (true from when its lamps
-- light until its gates are up and dark again) and CrossingStopLine (the
-- middle of its lanes' stop line, where a car waits).

local street = world.Street -- the street's Spline; its TerrainPath is inside
local seat = world.AutoCar.DriverSeat
local chassis = world.AutoCar.Chassis
local RunService = game:GetService("RunService")

local CRUISE = 25 -- units a second (about 32 km/h)
local EASE = 6 -- units a second, a second, it slows by (about 2 m/s²)
local SOFT = 4 -- units a second: below about this it eases off the brake
local GO = 6 -- units a second, a second, it speeds up by (about 2 m/s²)
local SMOOTH = 0.6 -- seconds it takes to round off a change of speed
local HARDEST = 12 -- the hardest it would brake for a crossing (about 4 m/s²)
local LOOK_AHEAD = 12
local FRONT = 5 -- from the chassis's middle to its front
local SHORT = 1 -- how far short of the line its front stops
local PAST = 1.5 -- how far past the line its front is once it's gone over
local lane = street.Street.Width / 4 -- the right-hand lane's middle

local END = 20 -- how far short of the street's end it stops
local passed = {} -- stop lines it has passed: it never stops after one
local finished = false
local allowed = 0 -- the speed it lets itself reach, rising gently
local planned = 0 -- the speed it's going for, rounded off

-- The speed from which it can stop in `room` units: braking at EASE, and
-- easing off the brake over the last few units, as a driver does, so it
-- comes to rest without a jolt.
local function stoppingFrom(room)
	if room <= 0 then
		return 0
	end
	return math.sqrt(2 * EASE * room + SOFT * SOFT) - SOFT
end

-- The stop lines on its side of the street, ahead of it or just passed:
-- how far along the street each is, and whether its crossing is closed.
local function stopLines(along)
	local lines = {}
	for _, part in ipairs(street:GetDescendants()) do
		local at = part:GetAttribute("CrossingStopLine")
		if at then
			local lineAlong = street:GetClosestDistance(at)
			local there = street:GetTransformAt(lineAlong)
			local onMySide = (at - there.Position):Dot(there.RightVector) > 0
			local key = math.floor(lineAlong)
			if onMySide and lineAlong > along - 20 then
				local line = lines[key] or { along = lineAlong, closed = false }
				line.closed = line.closed or part:GetAttribute("CrossingClosed") == true
				lines[key] = line
			end
		end
	end
	return lines
end

-- The speed to drive at now: cruising, or easing down to stop at the next
-- closed crossing's line. Once its front is past a line (or it couldn't
-- stop before it without braking hard), it goes on over the tracks and
-- never stops on them.
local function wanted(along, speed)
	local front = along + FRONT
	-- Easing to a stop at the street's end, too.
	local target = math.min(CRUISE, stoppingFrom(street.Length - END - front - speed * SMOOTH))
	for key, line in pairs(stopLines(along)) do
		local gap = line.along - front
		if gap < -PAST then
			passed[key] = true
		end
		if line.closed and not passed[key] then
			if speed > 1 and speed * speed / (2 * math.max(gap, 0.01)) > HARDEST then
				passed[key] = true -- too close to stop before the line: carry on across
			else
				-- Its rounding off takes it about SMOOTH seconds further.
				target = math.min(target, stoppingFrom(gap - SHORT - speed * SMOOTH))
			end
		elseif not line.closed and gap > 0 then
			passed[key] = nil
		end
	end
	return target
end

RunService.Update:Connect(function(dt)
	if finished then
		return
	end
	local here = chassis.Position
	local along = street:GetClosestDistance(here)
	local forward = chassis.Transform.LookVector
	local speed = chassis.AssemblyLinearVelocity:Dot(forward)
	if along + FRONT >= street.Length - END - 1 and speed < 0.5 then
		finished = true
		seat.Throttle = 0
		seat.Steer = 0
		seat.HandBrake = true
		print("The car reached the end of the street")
		return
	end
	local target = wanted(along, speed)
	-- Pulling away gently: the speed it allows itself rises at GO. Then
	-- every change rounded off, so it never jolts from speeding up to
	-- slowing down.
	allowed = math.min(allowed + GO * dt, target)
	planned = planned + (allowed - planned) * math.min(dt / SMOOTH, 1)
	target = planned
	if target < 0.3 and speed < 0.5 then
		-- Waiting at the line, held there by the hand brake.
		seat.HandBrake = true
		seat.Throttle = 0
		seat.Steer = 0
		return
	end
	seat.HandBrake = false
	seat.Throttle = math.clamp((target - speed) / 4, -1, 1)
	local ahead = street:GetTransformAt(along + LOOK_AHEAD)
	local aim = ahead.Position + ahead.RightVector * lane
	local side = (aim - here).Unit:Dot(chassis.Transform.RightVector)
	seat.Steer = math.clamp(side * 3, -1, 1)
end)

print("The car drives down the street and stops for the level crossing")
