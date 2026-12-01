local pad = world.Pad
local chime = world.Chime
local music = world.Music

music:Play()
pad.Touched:Connect(function()
    chime:Play()
end)
