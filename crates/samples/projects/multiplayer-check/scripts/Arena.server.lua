-- START HERE: a multiplayer check (Roblox parity RP-01). Join with as many
-- players and bots as you like; everything here is changed by the server
-- and must look the same on every device:
--
-- * the time of day steps forward every second, and the weather changes
--   every 20 seconds;
-- * eight pads take the colour of whoever stepped on them last, and each
--   pad stepped on scores a point (Tab shows the scoreboard);
-- * the gate opens and closes every 6 seconds, and the fountain's sparks
--   switch on and off with it;
-- * six balls roll about, pushed by players and by a blast every 8 seconds;
-- * a beacon hovers over each player where their device last pointed
--   (an Unreliable NetworkEvent, many times a second);
-- * pressing F (Check.client.lua) counts a press for everyone and sets off
--   a burst on every screen.
--
-- Every second the server writes what it sees as one line of text
-- (`SyncState`) and each device compares its own copy of the world with
-- it (Check.client.lua), and reports back. The server prints a summary
-- line every 10 seconds: `[SYNC] tick ... players match ...`.
local Players = game:GetService("Players")
local SharedStorage = game:GetService("SharedStorage")
local RunService = game:GetService("RunService")
local Lighting = game:GetService("Lighting")

local PAD_COUNT = 8
local BALL_COUNT = 6
local PAD_REACH = 3.5

local presses = SharedStorage.Presses
local syncReport = SharedStorage.SyncReport
local pointer = SharedStorage.Pointer
local burst = SharedStorage.Burst

-- Many small messages a second: let them be lost rather than queue (RP-06).
-- An engine without `Unreliable` sends them reliably instead.
pcall(function()
	pointer.Unreliable = true
end)

local PALETTE = {
	Color.fromRGB(230, 80, 70),
	Color.fromRGB(70, 160, 230),
	Color.fromRGB(240, 200, 60),
	Color.fromRGB(120, 210, 110),
	Color.fromRGB(190, 110, 220),
	Color.fromRGB(250, 150, 60),
}
local GREY = Color.fromRGB(150, 150, 150)

local function part(name, position, size, color, parent)
	local p = Instance.new("Part")
	p.Name = name
	p.Anchored = true
	p.Position = position
	p.Size = size
	p.Color = color
	p.Parent = parent or world
	return p
end

-- The pads, in a ring.
local padFolder = Instance.new("Folder")
padFolder.Name = "Pads"
padFolder.Parent = world
local pads = {}
for i = 1, PAD_COUNT do
	local angle = (i - 1) / PAD_COUNT * math.pi * 2
	local pad = part(
		"Pad" .. i,
		Vector3.new(math.cos(angle) * 22, 0.1, math.sin(angle) * 22),
		Vector3.new(6, 0.2, 6),
		GREY,
		padFolder
	)
	pad:SetAttribute("Owner", "")
	pads[i] = pad
end

-- Walls round the floor, so balls and wandering players stay in.
local wallFolder = Instance.new("Folder")
wallFolder.Name = "Walls"
wallFolder.Parent = world
for _, wall in { { 0, 61, 124, 2 }, { 0, -61, 124, 2 }, { 61, 0, 2, 124 }, { -61, 0, 2, 124 } } do
	local w = part("Wall", Vector3.new(wall[1], 5, wall[2]), Vector3.new(wall[3], 10, wall[4]), GREY, wallFolder)
	w.Transparency = 0.6
end

-- The gate and the fountain.
local gate = part("Gate", Vector3.new(0, 4, -30), Vector3.new(14, 8, 1), Color.fromRGB(120, 80, 50))
local fountain = part("Fountain", Vector3.new(0, 1, 0), Vector3.new(4, 2, 4), Color.fromRGB(200, 200, 210))
local sparks = Instance.new("ParticleEmitter")
sparks.Name = "Sparks"
sparks.Rate = 40
sparks.Speed = 12
sparks.Enabled = false
sparks.Parent = fountain

-- The balls.
local ballFolder = Instance.new("Folder")
ballFolder.Name = "Balls"
ballFolder.Parent = world
local balls = {}
for i = 1, BALL_COUNT do
	local ball = Instance.new("Part")
	ball.Name = "Ball" .. i
	ball.Shape = Enum.PartType.Ball
	ball.Size = Vector3.new(3, 3, 3)
	ball.Position = Vector3.new((i - 3.5) * 6, 3, 12)
	ball.Color = PALETTE[(i - 1) % #PALETTE + 1]
	ball.Anchored = false
	ball.Parent = ballFolder
	balls[i] = ball
end

-- The weather.
local weather = Instance.new("Weather")
weather.Precipitation = "None"
weather.TransitionTime = 2
weather.Parent = Lighting
local WEATHERS = { "None", "Rain", "Snow", "None", "Sleet" }

-- Beacons, one a player.
local beaconFolder = Instance.new("Folder")
beaconFolder.Name = "Beacons"
beaconFolder.Parent = world

local function colorOf(player)
	return PALETTE[(player.UserId % #PALETTE) + 1]
end

Players.PlayerAdded:Connect(function(player)
	local stats = Instance.new("Folder")
	stats.Name = "scoreboard"
	local points = Instance.new("IntValue")
	points.Name = "Points"
	points.Parent = stats
	stats.Parent = player
	local beacon = part("Beacon_" .. player.Name, Vector3.new(0, 12, 0), Vector3.new(1, 1, 1), colorOf(player), beaconFolder)
	beacon.CanCollide = false
	beacon:SetAttribute("Player", player.Name)
end)

Players.PlayerRemoving:Connect(function(player)
	local beacon = beaconFolder:FindFirstChild("Beacon_" .. player.Name)
	if beacon then
		beacon:Destroy()
	end
end)

-- What a device points at: moves its beacon (finite numbers only).
local pointerCounts = {}
pointer.OnServerEvent:Connect(function(player, at)
	if typeof(at) ~= "Vector3" or at.X ~= at.X or math.abs(at.X) > 1000 or math.abs(at.Z) > 1000 then
		return
	end
	pointerCounts[player.Name] = (pointerCounts[player.Name] or 0) + 1
	local beacon = beaconFolder:FindFirstChild("Beacon_" .. player.Name)
	if beacon then
		beacon.Position = Vector3.new(at.X, math.clamp(at.Y, 0, 50) + 6, at.Z)
	end
end)

-- A press: counted for everyone, and a burst on every screen.
burst.OnServerEvent:Connect(function(player)
	presses.Value += 1
	burst:FireAllClients(player.Name, presses.Value)
end)

-- Pads: whoever stands on one last owns it.
RunService.Update:Connect(function()
	for _, player in Players:GetPlayers() do
		local character = player.Character
		if not character or not character.Parent then
			continue
		end
		local at = character:GetPivot().Position
		for _, pad in pads do
			local flat = Vector3.new(at.X - pad.Position.X, 0, at.Z - pad.Position.Z)
			if flat.Magnitude < PAD_REACH and at.Y < 6 and pad:GetAttribute("Owner") ~= player.Name then
				pad:SetAttribute("Owner", player.Name)
				pad.Color = colorOf(player)
				local stats = player:FindFirstChild("scoreboard")
				if stats then
					stats.Points.Value += 1
				end
			end
		end
	end
end)

-- The state every device must agree on, as one line.
local function round(n)
	return math.floor(n * 100 + 0.5)
end
local function colorText(c)
	return string.format("%d,%d,%d", math.floor(c.R * 255 + 0.5), math.floor(c.G * 255 + 0.5), math.floor(c.B * 255 + 0.5))
end
local function stateLine(tick)
	local parts = { "t" .. tick, "clock" .. round(Lighting.ClockTime), "w" .. tostring(weather.Precipitation) }
	for _, pad in pads do
		table.insert(parts, pad.Name .. "=" .. colorText(pad.Color))
	end
	table.insert(parts, "gate" .. round(gate.Transparency) .. tostring(gate.CanCollide))
	table.insert(parts, "sparks" .. tostring(sparks.Enabled))
	table.insert(parts, "presses" .. presses.Value)
	local scores = {}
	for _, player in Players:GetPlayers() do
		local stats = player:FindFirstChild("scoreboard")
		if stats then
			table.insert(scores, player.Name .. ":" .. stats.Points.Value)
		end
	end
	table.sort(scores)
	table.insert(parts, table.concat(scores, ";"))
	return table.concat(parts, "|")
end

-- What devices said about the last tick.
local reports = {}
syncReport.OnServerEvent:Connect(function(player, tick, matches, ballDrift, characterDrift)
	if type(tick) ~= "number" or type(matches) ~= "boolean" then
		return
	end
	reports[player.Name] = {
		tick = tick,
		matches = matches,
		ballDrift = tonumber(ballDrift) or 0,
		characterDrift = tonumber(characterDrift) or 0,
	}
	if not matches then
		print(string.format("[SYNC] MISMATCH %s at tick %d", player.Name, tick))
	end
end)

local tick = 0
local lastSummary = os.clock()
local weatherIndex = 1
while true do
	task.wait(1)
	tick += 1
	Lighting.ClockTime = (6 + tick * 0.1) % 24
	if tick % 20 == 0 then
		weatherIndex = weatherIndex % #WEATHERS + 1
		weather.Precipitation = WEATHERS[weatherIndex]
	end
	if tick % 6 == 0 then
		local open = gate.CanCollide
		gate.CanCollide = not open
		gate.Transparency = open and 0.8 or 0
		sparks.Enabled = open
	end
	if tick % 8 == 0 then
		for _, ball in balls do
			ball:ApplyImpulse(Vector3.new(math.random(-40, 40), 30, math.random(-40, 40)) * ball:GetMass())
		end
	end
	-- Anything that got out anyway comes back.
	for i, ball in balls do
		if ball.Position.Y < -20 then
			ball.AssemblyLinearVelocity = Vector3.zero
			ball.Position = Vector3.new((i - 3.5) * 6, 3, 12)
		end
	end
	for _, player in Players:GetPlayers() do
		local character = player.Character
		if character and character.Parent and character:GetPivot().Position.Y < -20 then
			character:PivotTo(Transform.new(0, 4, 30))
		end
	end
	-- Where the server has things now, for drift checks on devices.
	for _, ball in balls do
		ball:SetAttribute("At", ball.Position)
	end
	for _, player in Players:GetPlayers() do
		if player.Character and player.Character.Parent then
			player.Character:SetAttribute("At", player.Character:GetPivot().Position)
		end
	end
	world:SetAttribute("SyncState", stateLine(tick))
	world:SetAttribute("SyncTick", tick)

	if tick % 10 == 0 then
		local total, matching, stale = 0, 0, 0
		local ballDrift, characterDrift = 0, 0
		for _, player in Players:GetPlayers() do
			total += 1
			local report = reports[player.Name]
			if report and tick - report.tick <= 5 then
				if report.matches then
					matching += 1
				end
				ballDrift = math.max(ballDrift, report.ballDrift)
				characterDrift = math.max(characterDrift, report.characterDrift)
			else
				stale += 1
			end
		end
		local pointerRate = 0
		for name, count in pointerCounts do
			pointerRate += count
			pointerCounts[name] = 0
		end
		local seconds = math.max(os.clock() - lastSummary, 0.001)
		lastSummary = os.clock()
		print(string.format(
			"[SYNC] tick %d: %d/%d players match, %d not reporting, max ball drift %.1f, max character drift %.1f, pointer messages %.0f/s, presses %d",
			tick, matching, total, stale, ballDrift, characterDrift, pointerRate / seconds, presses.Value
		))
	end
end
