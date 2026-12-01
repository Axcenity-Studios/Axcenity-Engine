-- Keeps the score. Other Scripts add to it with the Scored ScriptEvent,
-- and ClientScripts ask for it with the GetScore NetworkFunction.
local SharedStorage = game:GetService("SharedStorage")
local HttpService = game:GetService("HttpService")

local score = 0

SharedStorage.Scored.Event:Connect(function(points)
    score += points
end)

-- A ScriptFunction: Scripts on this side call it with Invoke.
SharedStorage.Double.OnInvoke = function(points)
    return points * 2
end

-- Answers InvokeServer: the score, and the same as JSON.
SharedStorage.GetScore.OnServerInvoke = function(player)
    return score, HttpService:JSONEncode({ player = player.Name, score = score })
end
