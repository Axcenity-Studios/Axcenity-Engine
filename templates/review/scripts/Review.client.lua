-- The review kit's panel (engineering toolkit M9): walk the world as it
-- will be built, read the review pins left in the editor
-- (Build > Measure > Pin) and switch between the design options
-- (the VariantSets in the Layers panel). Nothing here changes the saved
-- world.
--
-- The Review button at the top right opens the panel. Its Pins list
-- names every pin in Workspace.Annotations with its status; clicking one
-- takes you to it. Its Options list has a row for each VariantSet: click
-- an option to switch to it, or "As built" to go back. In a hosted
-- review everyone sees the same option.
--
-- The panel is the Review Screen (assets/prefabs/Review.prefab.json, open
-- it in the UI Designer) and its look is review.css. Each pin also gets
-- its label over it in the world, a Billboard made here (set ShowLabels
-- to false to leave them out).
local SharedStorage = game:GetService("SharedStorage")

local LocalGui = require(SharedStorage:WaitForChild("LocalGui"))

local ShowLabels = true
-- Rows' height and the gap between them, in pixels.
local ROW = 34
local GAP = 4

local gui = LocalGui.claim("Review")
local open = gui:WaitForChild("ReviewButton")
local panel = gui:WaitForChild("Panel")
local pinList = panel:WaitForChild("Pins")
local optionList = panel:WaitForChild("Options")
local empty = panel:WaitForChild("NoPins")

local optionsFunction = SharedStorage:WaitForChild("ReviewOptions")
local choose = SharedStorage:WaitForChild("ReviewChoose")
local goTo = SharedStorage:WaitForChild("ReviewGoTo")

local STATUS_WORDS = {
	Open = "Open",
	InProgress = "In progress",
	Resolved = "Resolved",
}

local function pins()
	local folder = world:FindFirstChild("Annotations")
	local found = {}
	if folder then
		for _, pin in folder:GetDescendants() do
			if pin:IsA("Annotation") then
				table.insert(found, pin)
			end
		end
	end
	return found
end

local function title(pin): string
	if pin.Label ~= "" then
		return pin.Label
	end
	return pin.Name
end

local function row(parent, index: number, name: string, text: string, class: string)
	local button = Instance.new("Button")
	button.Name = name
	button.Text = text
	button.Class = class
	button.Position = UDim2.new(0, 0, 0, (index - 1) * (ROW + GAP))
	button.Size = UDim2.new(1, -8, 0, ROW)
	button.Parent = parent
	return button
end

local function heading(parent, index: number, text: string)
	local label = Instance.new("Label")
	label.Name = "Set" .. index
	label.Text = text
	label.Class = "rv-set"
	label.BackgroundTransparency = 1
	label.Position = UDim2.new(0, 0, 0, (index - 1) * (ROW + GAP))
	label.Size = UDim2.new(1, -8, 0, ROW)
	label.Parent = parent
	return label
end

local function showPins()
	pinList:ClearAllChildren()
	local listed = pins()
	empty.Visible = #listed == 0
	for index, pin in listed do
		local status = STATUS_WORDS[pin.Status.Name] or pin.Status.Name
		local button = row(pinList, index, pin.Name, title(pin) .. "  ·  " .. status, "rv-row")
		if pin.Text ~= "" then
			button.Tooltip = pin.Text
		end
		button.Activated:Connect(function()
			goTo:FireServer(pin)
		end)
	end
	pinList.CanvasSize = UDim2.new(0, 0, 0, #listed * (ROW + GAP))
end

local function showOptions()
	optionList:ClearAllChildren()
	local sets = optionsFunction:InvokeServer()
	local index = 0
	for _, set in sets do
		index += 1
		heading(optionList, index, set.name)
		local choices = { { label = "As built", variant = nil } }
		for _, variant in set.variants do
			table.insert(choices, { label = variant, variant = variant })
		end
		for _, choice in choices do
			index += 1
			local active = (choice.variant or "") == set.active
			local class = if active then "rv-row rv-active" else "rv-row"
			local button = row(optionList, index, set.name .. "/" .. choice.label, choice.label, class)
			button.Activated:Connect(function()
				choose:FireServer(set.name, choice.variant)
				task.wait(0.1)
				showOptions()
			end)
		end
	end
	optionList.CanvasSize = UDim2.new(0, 0, 0, index * (ROW + GAP))
end

local function labelPins()
	for _, pin in pins() do
		if not pin:FindFirstChild("ReviewLabel") then
			local board = Instance.new("Billboard")
			board.Name = "ReviewLabel"
			board.Size = UDim2.new(0, 220, 0, 30)
			board.UnitsOffset = Vector3.new(0, 1.5, 0)
			board.MaxDistance = 400
			local label = Instance.new("Label")
			label.Text = title(pin)
			label.Class = if pin.Status.Name == "Resolved" then "rv-pin rv-resolved" else "rv-pin"
			label.Size = UDim2.new(1, 0, 1, 0)
			label.Parent = board
			board.Parent = pin
		end
	end
end

open.Activated:Connect(function()
	panel.Visible = not panel.Visible
	if panel.Visible then
		showPins()
		showOptions()
	end
end)

panel:WaitForChild("Close").Activated:Connect(function()
	panel.Visible = false
end)

if ShowLabels then
	labelPins()
end
