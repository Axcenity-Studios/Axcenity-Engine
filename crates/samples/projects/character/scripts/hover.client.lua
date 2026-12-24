local InputService = game:GetService("InputService")

-- A ClientScript: H hovers. "Hover" is a custom movement mode, so the
-- ThirdPersonController stops walking, jumping, crouching and falling, and
-- this script moves the character instead. H again clears the mode, and the
-- character walks or runs as it did before. 6 and 7 do the same from blocks.

local RunService = game:GetService("RunService")

local SPEED = 12

-- The character's controller and body, looked up each time: a character
-- can be replaced while the game runs (in a VR headset, for one), and the
-- old one's parts are gone with it.
local function parts()
    local character = world:FindFirstChild("Character")
    local controller = character and character:FindFirstChild("ThirdPersonController")
    local body = character and character:FindFirstChild("Body")
    return controller, body
end

InputService.InputBegan:Connect(function(input)
    if input.KeyCode == Enum.KeyCode.H then
        local controller = parts()
        if not controller then
            return
        end
        if controller.Movement == "Hover" then
            controller.Movement = ""
        else
            controller.Movement = "Hover"
        end
    end
end)

-- While hovering, E rises, Q sinks, and W goes where the camera looks.
RunService.Update:Connect(function(seconds)
    local controller, body = parts()
    if not controller or not body or controller.Movement ~= "Hover" then
        return
    end
    local move = Vector3.new(0, 0, 0)
    if InputService:IsKeyDown(Enum.KeyCode.E) then
        move = move + Vector3.new(0, 1, 0)
    end
    if InputService:IsKeyDown(Enum.KeyCode.Q) then
        move = move - Vector3.new(0, 1, 0)
    end
    if InputService:IsKeyDown(Enum.KeyCode.W) then
        local look = world.CurrentCamera.LookVector
        local ahead = Vector3.new(look.X, 0, look.Z)
        if ahead.Magnitude > 0 then
            move = move + ahead.Unit
        end
    end
    body.Position = body.Position + move * (SPEED * seconds)
end)
