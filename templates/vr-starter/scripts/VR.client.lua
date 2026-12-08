-- START HERE: a game for a VR headset, which also plays on a monitor.
--
-- To play in the headset: start your headset's link (SteamVR, WiVRn, the
-- Quest's Link), then pick VR Headset in the menu beside Play. A built
-- game finds the headset by itself (File > Build Game > VR Headset:
-- Optional, which this project starts with).
--
-- Everything about the headset comes from XRService:
--   XR.Enabled                        whether the game is in a headset now
--   XR:GetHeadTransform()             where the player's head is
--   XR:GetHandTransform(hand)         where a hand is (Enum.XRHand.Left or Right)
--   XR:GetAimTransform(hand)          where a controller points
--   XR:Vibrate(hand, strength, seconds)
--   XR.MoveMode, XR.TurnMode          teleport or smooth; snap or smooth turns
--   XR.MovementEnabled = false        to move the player yourself
--   XR.Teleported                     fires after each teleport
-- The controllers are also a gamepad: bind their buttons in File > Input.
local Players = game:GetService("Players")
local SharedStorage = game:GetService("SharedStorage")
local RunService = game:GetService("RunService")
local XR = game:GetService("XRService")

local LocalGui = require(SharedStorage:WaitForChild("LocalGui"))
local touched = SharedStorage:WaitForChild("OrbTouched")
local wearing = SharedStorage:WaitForChild("InHeadset")
local hud = LocalGui.claim("Hud")
local orbs = world:WaitForChild("Orbs")

local TOUCH = 1.1 -- how near a hand must come to an orb's middle
local HANDS = { Enum.XRHand.Left, Enum.XRHand.Right }

-- The HUD: your orbs, from your scoreboard.
local count = Players.LocalPlayer:WaitForChild("scoreboard"):WaitForChild("Orbs")
local function showCount()
	hud.Orbs.Text = "Orbs: " .. count.Value
end
count.Changed:Connect(showCount)
showCount()

-- The button that changes how the stick moves you, and the hint, are for
-- someone in a headset. The game can enter and leave one while it plays
-- (the editor's Play Here), so this is checked as it goes.
local inHeadset = nil
local function showHeadset()
	if inHeadset == XR.Enabled then
		return
	end
	inHeadset = XR.Enabled
	-- The server pops orbs for hands in a headset, and for feet otherwise.
	wearing:FireServer(inHeadset)
	hud.MoveMode.Visible = inHeadset
	hud.Teleports.Visible = inHeadset
	if inHeadset then
		hud.Hint.Text = "Push the stick to point where to stand. Reach out and touch an orb."
	else
		hud.Hint.Text = "Walk into the glowing orbs. Escape for the menu."
	end
end

local function showMoveMode()
	hud.MoveMode.Text = "Movement: " .. XR.MoveMode.Name
end
hud.MoveMode.Activated:Connect(function()
	if XR.MoveMode == Enum.XRMoveMode.Teleport then
		XR.MoveMode = Enum.XRMoveMode.Smooth
	else
		XR.MoveMode = Enum.XRMoveMode.Teleport
	end
	showMoveMode()
end)

local teleports = 0
XR.Teleported:Connect(function(_position)
	teleports = teleports + 1
	hud.Teleports.Text = "Teleports: " .. teleports
end)

-- Each frame: a hand that reaches an orb pops it, with a buzz in that
-- hand. The server decides (Orbs.server.lua); the buzz doesn't wait.
local reached = {}
RunService.Update:Connect(function()
	showHeadset()
	if not inHeadset then
		return
	end
	-- The game menu's VR page changes the movement too.
	showMoveMode()
	for _, hand in HANDS do
		local at = XR:GetHandTransform(hand)
		if not at then
			continue
		end
		for _, orb in orbs:GetChildren() do
			local near = orb.Transparency < 1 and (orb.Position - at.Position).Magnitude < TOUCH
			local key = hand.Name .. orb.Name
			if near and not reached[key] then
				XR:Vibrate(hand, 0.6, 0.08)
				touched:FireServer(orb, at.Position)
			end
			reached[key] = near
		end
	end
end)
