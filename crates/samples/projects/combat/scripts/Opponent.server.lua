-- START HERE: the sparring partner. A copy of the players' own character
-- with a Fighter that this script fights with (PlayerControlled off): it
-- walks up to the nearest player and circles just out of their reach,
-- steps in to throw jabs, combos and now and then a heavy blow (its
-- Fighter steps it back out after), and sometimes raises its guard when
-- you swing. Knock it out
-- to win the round; a new one steps in. Change the numbers below to make
-- it harder or easier.
local Players = game:GetService("Players")
local PlayerSetup = game:GetService("PlayerSetup")
local RunService = game:GetService("RunService")

local REACH = 3.4 -- units apart it keeps: just out of a jab's reach (the default character is 5 tall)
local CLOSE = 2.8 -- nearer than this, it steps back out
local WALK_SCALE = 0.6 -- how fast it closes in, times its walk speed
local CIRCLE_SCALE = 0.3 -- how fast it circles round you, times its walk speed
local CIRCLE_TURN = { 0.8, 2.2 } -- seconds before it circles the other way, at random
local PAUSE = { 0.9, 1.8 } -- seconds between its attacks, at random in this range
local COMBO_CHANCE = 0.5 -- how often a jab goes on into the cross (and the hook)
local HEAVY_CHANCE = 0.2 -- how often it throws a heavy blow instead
local BLOCK_CHANCE = 0.35 -- how often it raises its guard when you swing
local NEXT_ROUND = 3 -- seconds before a new opponent steps in

local start = world:WaitForChild("OpponentStart")
local opponent, fighter, controller
local cooldown = 0
local guardFor = 0
local circle, circleFor = 1, 0
local sawSwing = false

-- The round's score, on the World for every device's HUD to show.
world:SetAttribute("Won", 0)
world:SetAttribute("Lost", 0)
world:SetAttribute("Status", "")

-- Its look: a red T-shirt (yours is blue), in the World's Looks folder.
local RED = world:WaitForChild("Looks"):WaitForChild("RedCorner")

local function rootOf(character)
	return character and character:FindFirstChild("HumanoidRootPart")
end

local function alive(character)
	local health = character and character:FindFirstChildWhichIsA("Health")
	return health ~= nil and health.Health > 0
end

local function spawnOpponent()
	local model = PlayerSetup:WaitForChild("StarterCharacter"):Clone()
	model.Name = "Opponent"
	-- Feet on the start marker. A Model's pivot is the middle of its
	-- parts, so lift it by how far that is above its root's bottom. (It
	-- turns to the player as it walks up: its controller faces the way it
	-- walks.)
	local root = rootOf(model)
	local lift = model:GetPivot().Position.Y - (root.Position.Y - root.Size.Y / 2)
	model:PivotTo(Transform.new(start.Position + Vector3.new(0, lift, 0)))
	-- Knocked out, it falls (a ragdoll) rather than standing at 0.
	local humanoid = Instance.new("Humanoid")
	humanoid.RagdollOnDeath = true
	humanoid.Parent = model
	fighter = Instance.new("Fighter")
	fighter.PlayerControlled = false
	fighter.Parent = model
	model.Parent = world
	humanoid:ApplyDescription(RED)
	controller = model:FindFirstChild("ThirdPersonController")
	-- Its feet stay planted and step as it moves in to punch, like the
	-- players' (PlayerSetup's CharacterFootPlacement), instead of
	-- gliding along the floor.
	controller.FootPlacement = true
	opponent = model
	cooldown = 1.5
	model:FindFirstChildWhichIsA("Health").Died:Connect(function()
		world:SetAttribute("Won", world:GetAttribute("Won") + 1)
		world:SetAttribute("Status", "Knockout! A new opponent steps in...")
		task.delay(NEXT_ROUND, function()
			model:Destroy()
			world:SetAttribute("Status", "")
			spawnOpponent()
		end)
	end)
end

local function nearestPlayer(from)
	local best, bestDistance = nil, math.huge
	for _, player in Players:GetPlayers() do
		local character = player.Character
		local root = rootOf(character)
		if root and alive(character) then
			local distance = (root.Position - from).Magnitude
			if distance < bestDistance then
				best, bestDistance = character, distance
			end
		end
	end
	return best
end

local function attack()
	local roll = math.random()
	if roll < HEAVY_CHANCE then
		fighter:HeavyAttack()
		return
	end
	fighter:Attack()
	-- A press during an attack chains the next once its blow is past.
	if math.random() < COMBO_CHANCE then
		task.delay(0.3, function()
			if fighter.Parent then
				fighter:Attack()
			end
		end)
		if math.random() < COMBO_CHANCE then
			task.delay(0.65, function()
				if fighter.Parent then
					fighter:Attack()
				end
			end)
		end
	end
end

RunService.Update:Connect(function(dt)
	if not opponent or not alive(opponent) or not controller then
		return
	end
	local me = rootOf(opponent)
	local target = nearestPlayer(me.Position)
	if not target then
		controller.MoveDirection = Vector3.zero
		return
	end
	local offset = rootOf(target).Position - me.Position
	offset = Vector3.new(offset.X, 0, offset.Z)
	local distance = offset.Magnitude
	cooldown -= dt
	guardFor -= dt
	-- Your swing: sometimes it guards, once per swing.
	local theirs = target:FindFirstChildOfClass("Fighter")
	local swinging = theirs ~= nil and theirs.State == "Attacking"
	if swinging and not sawSwing and distance < REACH + 2 and fighter.State ~= "Attacking" then
		if math.random() < BLOCK_CHANCE then
			fighter:Block(true)
			guardFor = 0.6
		end
	end
	sawSwing = swinging
	if fighter.State == "Blocking" then
		controller.MoveDirection = Vector3.zero
		if guardFor <= 0 then
			fighter:Block(false)
		end
		return
	end
	if fighter.State ~= "Ready" then
		controller.MoveDirection = Vector3.zero
		return
	end
	if distance > REACH + 1 then
		controller.MoveDirection = offset.Unit * WALK_SCALE
		return
	end
	-- In range: round you, a little in and out, now one way, now the other,
	-- keeping just out of reach; it steps in only to punch.
	circleFor -= dt
	if circleFor <= 0 then
		circle = -circle
		circleFor = CIRCLE_TURN[1] + math.random() * (CIRCLE_TURN[2] - CIRCLE_TURN[1])
	end
	local round = Vector3.new(-offset.Unit.Z, 0, offset.Unit.X) * circle * CIRCLE_SCALE
	local keep = offset.Unit * math.clamp((distance - REACH) * 0.5, -0.5, 0.5)
	if distance < CLOSE then
		keep = -offset.Unit * 0.5
	end
	controller.MoveDirection = round + keep
	if cooldown <= 0 then
		attack()
		cooldown = PAUSE[1] + math.random() * (PAUSE[2] - PAUSE[1])
	end
end)

-- A player knocked out loses the round.
local function watch(character)
	local health = character:WaitForChild("Health")
	health.Died:Connect(function()
		world:SetAttribute("Lost", world:GetAttribute("Lost") + 1)
		world:SetAttribute("Status", "You were knocked out. Back in a moment...")
		task.delay(Players.RespawnTime, function()
			world:SetAttribute("Status", "")
		end)
	end)
end
Players.PlayerAdded:Connect(function(player)
	player.CharacterAdded:Connect(watch)
end)
for _, player in Players:GetPlayers() do
	player.CharacterAdded:Connect(watch)
	if player.Character then
		watch(player.Character)
	end
end

-- A character placed in the World before a player joins would become
-- theirs, so the first opponent steps in once a player has a character.
local first = Players:GetPlayers()[1] or Players.PlayerAdded:Wait()
if not first.Character then
	first.CharacterAdded:Wait()
end
spawnOpponent()
