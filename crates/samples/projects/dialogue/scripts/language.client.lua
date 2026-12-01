-- L switches between English and Spanish; the dialogue box and the quest
-- tracker change at once.
local InputService = game:GetService("InputService")
local LocalizationService = game:GetService("LocalizationService")

InputService.InputBegan:Connect(function(input)
	if input.KeyCode == Enum.KeyCode.L then
		if LocalizationService.Language == "English" then
			LocalizationService.Language = "Español"
		else
			LocalizationService.Language = "English"
		end
	end
end)
