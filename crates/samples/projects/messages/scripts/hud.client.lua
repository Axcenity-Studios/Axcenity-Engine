-- Asks the server for the score every two seconds. InvokeServer waits for
-- the answer.
local SharedStorage = game:GetService("SharedStorage")

while true do
    task.wait(2)
    local score, saved = SharedStorage.GetScore:InvokeServer()
    print("Score: " .. score .. " " .. saved)
end
