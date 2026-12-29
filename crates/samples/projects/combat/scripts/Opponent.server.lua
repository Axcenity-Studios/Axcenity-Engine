-- START HERE: the sparring partner. A copy of the players' own character
-- with a Fighter that this script fights with (PlayerControlled off): it
-- walks up to the nearest player, throws jabs, combos and now and then a
-- heavy blow, and sometimes raises its guard when you swing. Knock it out
-- to win the round; a new one steps in. Change the numbers below to make
-- it harder or easier.
local Players = game:GetService("Players")
local PlayerSetup = game:GetService("PlayerSetup")
local RunService = game:GetService("RunService")
local HttpService = game:GetService("HttpService")

local REACH = 5 -- units: close enough to punch (the default character is 5 tall)
local WALK_SCALE = 0.6 -- how fast it closes in, times its walk speed
local PAUSE = { 0.9, 1.8 } -- seconds between its attacks, at random in this range
local COMBO_CHANCE = 0.5 -- how often a jab goes on into the cross (and the hook)
local HEAVY_CHANCE = 0.2 -- how often it throws a heavy blow instead
local BLOCK_CHANCE = 0.35 -- how often it raises its guard when you swing
local NEXT_ROUND = 3 -- seconds before a new opponent steps in

local start = world:WaitForChild("OpponentStart")
local opponent, fighter, controller
local cooldown = 0
local guardFor = 0
local sawSwing = false

-- The round's score, on the World for every device's HUD to show.
world:SetAttribute("Won", 0)
world:SetAttribute("Lost", 0)
world:SetAttribute("Status", "")

-- The library's plain T-shirt, tinted: the two fighters wear different
-- colours, so you can tell them apart at a glance. A character without the
-- human base's library keeps what it wears.
local TOP, TOP_MATERIAL = "makehuman/t-shirt-basic-tucked", "TShirtBasicTucked"

local function dress(character, colour)
	for _, avatar in character:GetChildren() do
		local look = avatar:IsA("Humanoid") and avatar:GetAppliedDescription()
		if look then
			if pcall(function()
				look:SetItem("top", TOP)
			end) then
				local data = HttpService:JSONDecode(look.Data)
				for _, item in data.items or {} do
					if item.id == TOP then
						item.materials = { [TOP_MATERIAL] = { tint = colour } }
					end
				end
				look.Data = HttpService:JSONEncode(data)
				avatar:ApplyDescription(look)
			end
			return
		end
	end
end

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
	-- In red, as its health is on the HUD (you're in blue).
	dress(model, "#ff4a3d")
	controller = model:FindFirstChild("ThirdPersonController")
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
	if distance > REACH then
		controller.MoveDirection = offset.Unit * WALK_SCALE
	else
		controller.MoveDirection = Vector3.zero
		if cooldown <= 0 then
			attack()
			cooldown = PAUSE[1] + math.random() * (PAUSE[2] - PAUSE[1])
		end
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
