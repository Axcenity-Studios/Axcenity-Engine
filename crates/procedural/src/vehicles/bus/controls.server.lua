-- Works the city bus's doors and kneel from the Model's attributes, so a
-- script, a bus line or the driver only sets those:
--   DoorsOpen: "None", "Front", "Rear" or "Both" (each door's two leaves
--     swing out, moved by the Mechanism in each leaf)
--   Kneel: true lowers the front kerb-side corner 9 cm (its wheel rides
--     that much higher on the body), false lifts it again
local TweenService = game:GetService("TweenService")

local bus = script.Parent
local LEAVES = {
	Front = { "FrontDoorFore", "FrontDoorAft" },
	Rear = { "RearDoorFore", "RearDoorAft" },
}
local KNEEL_TIME = 2.0
local KNEEL_DROP = 0.09 / 0.35 -- metres in units

local function doorsChanged()
	local open = bus:GetAttribute("DoorsOpen")
	for door, leaves in LEAVES do
		for _, name in leaves do
			local leaf = bus:FindFirstChild(name)
			local mechanism = leaf and leaf:FindFirstChildOfClass("Mechanism")
			if mechanism then
				mechanism.IsOpen = open == "Both" or open == door
			end
		end
	end
end

local body = bus:FindFirstChild("Body")
local wheel = body and body:FindFirstChild("FrontRight")
local level = wheel and wheel.Position

local function kneelChanged()
	if not wheel then
		return
	end
	local down = bus:GetAttribute("Kneel") == true
	local goal = if down then level + Vector3.new(0, KNEEL_DROP, 0) else level
	local info = TweenInfo.new(KNEEL_TIME, Enum.EasingStyle.Sine)
	TweenService:Create(wheel, info, { Position = goal }):Play()
end

bus:GetAttributeChangedSignal("DoorsOpen"):Connect(doorsChanged)
bus:GetAttributeChangedSignal("Kneel"):Connect(kneelChanged)
doorsChanged()
if bus:GetAttribute("Kneel") == true then
	kneelChanged()
end
