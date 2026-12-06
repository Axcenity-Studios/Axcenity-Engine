-- Each device checks its copy of the world against the server's
-- (Arena.server.lua): when `SyncState` changes, it builds the same line
-- from what it sees and reports whether they match, and how far the
-- balls and other players' characters are from where the server had them.
-- It also points (an Unreliable NetworkEvent, 10 times a second) and
-- presses F for a burst on every screen.
local Players = game:GetService("Players")
local SharedStorage = game:GetService("SharedStorage")
local RunService = game:GetService("RunService")
local InputService = game:GetService("InputService")
local Lighting = game:GetService("Lighting")

local me = Players.LocalPlayer
local syncReport = SharedStorage:WaitForChild("SyncReport")
local pointer = SharedStorage:WaitForChild("Pointer")
local burst = SharedStorage:WaitForChild("Burst")
local presses = SharedStorage:WaitForChild("Presses")

-- Replication can bring a tick's changes over more than one frame: a line
-- that doesn't match yet is checked again for this long before it counts.
local SETTLE_SECONDS = 1.5

local function round(n)
	return math.floor(n * 100 + 0.5)
end
local function colorText(c)
	return string.format("%d,%d,%d", math.floor(c.R * 255 + 0.5), math.floor(c.G * 255 + 0.5), math.floor(c.B * 255 + 0.5))
end

-- The same line as the server's `stateLine`, from this device's world.
local function stateLine(tick)
	local weather = Lighting:FindFirstChildOfClass("Weather")
	local pads = world:FindFirstChild("Pads")
	local gate = world:FindFirstChild("Gate")
	local fountain = world:FindFirstChild("Fountain")
	local sparks = fountain and fountain:FindFirstChild("Sparks")
	if not (weather and pads and gate and sparks) then
		return nil
	end
	local parts = { "t" .. tick, "clock" .. round(Lighting.ClockTime), "w" .. tostring(weather.Precipitation) }
	for i = 1, #pads:GetChildren() do
		local pad = pads:FindFirstChild("Pad" .. i)
		if not pad then
			return nil
		end
		table.insert(parts, pad.Name .. "=" .. colorText(pad.Color))
	end
	table.insert(parts, "gate" .. round(gate.Transparency) .. tostring(gate.CanCollide))
	table.insert(parts, "sparks" .. tostring(sparks.Enabled))
	table.insert(parts, "presses" .. presses.Value)
	local scores = {}
	for _, player in Players:GetPlayers() do
		local stats = player:FindFirstChild("scoreboard")
		if stats and stats:FindFirstChild("Points") then
			table.insert(scores, player.Name .. ":" .. stats.Points.Value)
		end
	end
	table.sort(scores)
	table.insert(parts, table.concat(scores, ";"))
	return table.concat(parts, "|")
end

local function drifts()
	local ballDrift, characterDrift = 0, 0
	local balls = world:FindFirstChild("Balls")
	if balls then
		for _, ball in balls:GetChildren() do
			local at = ball:GetAttribute("At")
			if typeof(at) == "Vector3" then
				ballDrift = math.max(ballDrift, (ball.Position - at).Magnitude)
			end
		end
	end
	for _, player in Players:GetPlayers() do
		local character = player.Character
		if player ~= me and character and character.Parent then
			local at = character:GetAttribute("At")
			if typeof(at) == "Vector3" then
				characterDrift = math.max(characterDrift, (character:GetPivot().Position - at).Magnitude)
			end
		end
	end
	return ballDrift, characterDrift
end

local function check()
	local tick = world:GetAttribute("SyncTick")
	local expected = world:GetAttribute("SyncState")
	if type(tick) ~= "number" or type(expected) ~= "string" then
		return
	end
	local ballDrift, characterDrift = drifts()
	local started = os.clock()
	local line = stateLine(tick)
	while line ~= expected and os.clock() - started < SETTLE_SECONDS do
		task.wait()
		if world:GetAttribute("SyncTick") ~= tick then
			return -- a newer tick came first; it is checked on its own
		end
		line = stateLine(tick)
	end
	if line ~= expected then
		warn("[SYNC] this device sees:  " .. tostring(line))
		warn("[SYNC] the server sees:   " .. expected)
	end
	syncReport:FireServer(tick, line == expected, ballDrift, characterDrift)
end

world:GetAttributeChangedSignal("SyncState"):Connect(function()
	task.spawn(check)
end)

-- Pointing: where this player's character is, a little ahead.
local since = 0
RunService.Update:Connect(function(step)
	since += step
	if since < 0.1 then
		return
	end
	since = 0
	local character = me.Character
	if character and character.Parent then
		local pivot = character:GetPivot()
		pointer:FireServer(pivot.Position + pivot.LookVector * 4)
	end
end)

-- F: a burst everyone sees.
InputService.InputBegan:Connect(function(input, processed)
	if not processed and input.KeyCode == Enum.KeyCode.F then
		burst:FireServer()
	end
end)

burst.OnClientEvent:Connect(function(name, count)
	print(string.format("[BURST] %s pressed F (%d presses)", tostring(name), count))
	local fountain = world:FindFirstChild("Fountain")
	if fountain then
		local flash = Instance.new("ParticleEmitter")
		flash.Rate = 0
		flash.Speed = 25
		flash.Parent = fountain
		flash:Emit(60)
		task.delay(3, function()
			flash:Destroy()
		end)
	end
end)
