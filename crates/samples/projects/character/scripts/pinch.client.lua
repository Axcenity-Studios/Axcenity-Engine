-- A ClientScript: in a VR headset, each pinch (thumb and index tips
-- together, or a controller's trigger) leaves a small glowing ball where
-- that hand is. While the right hand pinches, the newest ball grows with
-- how closed the pinch is. Outside a headset nothing happens.

local XR = game:GetService("XRService")
local RunService = game:GetService("RunService")

local newest = nil

XR.Pinched:Connect(function(hand)
    local at = XR:GetHandTransform(hand)
    if not at then
        return
    end
    local ball = Instance.new("Part")
    ball.Name = "Pinch" .. hand.Name
    ball.Shape = Enum.PartType.Ball
    ball.Anchored = true
    ball.CanCollide = false
    ball.Material = Enum.Material.Neon
    ball.Color = if hand == Enum.XRHand.Left
        then Color.fromRGB(90, 170, 255)
        else Color.fromRGB(255, 170, 70)
    ball.Size = Vector3.new(0.3, 0.3, 0.3)
    ball.Position = at.Position
    ball.Parent = world
    if hand == Enum.XRHand.Right then
        newest = ball
    end
    task.delay(4, function()
        if newest == ball then
            newest = nil
        end
        ball:Destroy()
    end)
end)

RunService.Update:Connect(function()
    if newest then
        local size = 0.3 + 0.5 * XR:GetPinch(Enum.XRHand.Right)
        newest.Size = Vector3.new(size, size, size)
    end
end)
