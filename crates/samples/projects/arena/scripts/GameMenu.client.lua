-- The game menu: Menu (Escape, or Start on a controller) pauses the game
-- and shows the rail on the left. Resume, Settings, Players, Multiplayer
-- (when MenuSettings turns it on: host, join and find games on the local
-- network), Save, Load, Reset character and Leave game; the Settings card
-- has a page each for
-- Graphics, Sound, Chat, Controls and Interface, and VR for someone
-- playing in a headset (how they move and turn). On a touch screen the
-- Controls page also opens the touch controls' edit mode.
--
-- START HERE in MenuSettings.module.lua for what's on and which actions
-- can be rebound. The menu itself is the GameMenu Screen (open it in the
-- UI Designer; it's a prefab, assets/prefabs/GameMenu.prefab.json), and its
-- look is menu.css.
--
-- A settings row is named after the setting it changes, and its Control
-- (a Dropdown, Toggle or Slider) is bound to it when the menu starts. So to
-- add one, copy a row in the UI Designer and rename it after another
-- UserGameSettings or GuiService property, such as "VolumetricFog" or
-- "CloudQuality"; to take one away, delete its row. A Dropdown lists the
-- Enum of the same name, or the one its Control's Enum attribute names.
local GuiService = game:GetService("GuiService")
local Players = game:GetService("Players")
local SharedStorage = game:GetService("SharedStorage")
local ChatService = game:GetService("ChatService")
local UserGameSettings = game:GetService("UserGameSettings")
local InputService = game:GetService("InputService")
local NetworkService = game:GetService("NetworkService")

local LocalGui = require(SharedStorage:WaitForChild("LocalGui"))
local settings = require(SharedStorage:WaitForChild("MenuSettings"))

local gui = LocalGui.claim("GameMenu")
local menuButton = gui:WaitForChild("MenuButton")
local backdrop = gui:WaitForChild("Backdrop")
local pause = gui:WaitForChild("Pause")
local buttons = pause:WaitForChild("Buttons")
local settingsCard = gui:WaitForChild("Settings")
local playersCard = gui:WaitForChild("Players")
-- A menu copied into a project before the Multiplayer card has none.
local multiplayerCard = gui:FindFirstChild("Multiplayer")
local confirm = gui:WaitForChild("Confirm")
local pages = settingsCard:WaitForChild("Pages")
local tabs = settingsCard:WaitForChild("Tabs")

local function on(name: string): boolean
	return settings[name] ~= false
end

-- Where each setting lives: GuiService's game UI settings, the chat and
-- the leaderboard; everything else is UserGameSettings (graphics, and the
-- master volume).
local OWNERS = {
	TextScale = GuiService,
	HighContrast = GuiService,
	ReducedMotion = GuiService,
	Captions = GuiService,
	CaptionSounds = GuiService,
	ChatEnabled = ChatService,
	LeaderboardEnabled = Players,
}

local function owner(setting: string)
	return OWNERS[setting] or UserGameSettings
end

-- Every row's Control and how to show its setting again, so a page shows
-- what's set now each time it opens (a new Quality changes the rest).
local refreshers = {}

local function refreshAll()
	for _, refresh in refreshers do
		refresh()
	end
end

local function readout(row, value: number)
	local shown = row:FindFirstChild("Readout")
	if shown then
		shown.Text = math.floor(value + 0.5) .. (row.Control:GetAttribute("Unit") or "")
	end
end

-- Binds `row.Control` to the setting the row is named after.
local function bind(row)
	local control = row:FindFirstChild("Control")
	local setting = row.Name
	if not control then
		return
	end
	local ok = pcall(function()
		return owner(setting)[setting]
	end)
	if not ok then
		-- Not a setting (a row of the game's own): leave it to its scripts.
		return
	end
	local target = owner(setting)
	if control:IsA("Dropdown") then
		local enum = Enum[control:GetAttribute("Enum") or setting]
		local names = {}
		for _, item in enum:GetEnumItems() do
			table.insert(names, item.Name)
		end
		control.Options = table.concat(names, "\n")
		table.insert(refreshers, function()
			control.Value = target[setting].Name
		end)
		control.ValueChanged:Connect(function(name)
			if name ~= "" and target[setting].Name ~= name then
				target[setting] = enum[name]
				refreshAll()
			end
		end)
	elseif control:IsA("Toggle") then
		table.insert(refreshers, function()
			control.Value = target[setting]
		end)
		control.ValueChanged:Connect(function(value)
			if target[setting] ~= value then
				target[setting] = value
			end
		end)
	elseif control:IsA("Slider") then
		-- The slider shows the value times its Scale attribute (100 shows
		-- a fraction as a percentage).
		local scale = control:GetAttribute("Scale") or 1
		if control:FindFirstChild("MasterVolume") then
			-- The engine keeps a slider with a MasterVolume child in step
			-- with the volume, from 0 to 1.
			scale = 1
			control:GetPropertyChangedSignal("Value"):Connect(function()
				readout(row, control.Value * 100)
			end)
			readout(row, control.Value * 100)
			return
		end
		table.insert(refreshers, function()
			control.Value = target[setting] * scale
			readout(row, control.Value)
		end)
		control.ValueChanged:Connect(function(value)
			readout(row, value)
			if math.abs(target[setting] * scale - value) > 1e-6 then
				target[setting] = value / scale
			end
		end)
	end
end

for _, page in pages:GetChildren() do
	local list = page:FindFirstChild("List")
	if list then
		for _, row in list:GetChildren() do
			bind(row)
		end
	end
end

-- Ray tracing only where the graphics card can.
local rayTracing = pages.Graphics.List:FindFirstChild("HardwareRayTracing")
if rayTracing and not UserGameSettings.RayTracingSupported then
	rayTracing.Visible = false
end

-- The display mode only where the game has a window of its own to change
-- (a built game, not the editor's Play).
local displayMode = pages.Graphics.List:FindFirstChild("DisplayMode")
if displayMode and not UserGameSettings.DisplayModeSupported then
	displayMode.Visible = false
end

-- Sound: a slider per SoundGroup players may set (UserAdjustable), copied
-- from the hidden GroupRow. The engine keeps a slider with an ObjectValue
-- named SoundGroup in step with that group's Volume.
local soundList = pages.Sound.List
local groupRow = soundList:WaitForChild("GroupRow")
for _, group in game:GetService("SoundService"):GetDescendants() do
	if group:IsA("SoundGroup") and group.UserAdjustable then
		local row = groupRow:Clone()
		row.Name = group.Name
		row.Label.Text = group.Name
		row.Hint.Text = "Sounds in the " .. group.Name .. " group."
		local link = Instance.new("ObjectValue")
		link.Name = "SoundGroup"
		link.Value = group
		link.Parent = row.Control
		row.Control:GetPropertyChangedSignal("Value"):Connect(function()
			readout(row, row.Control.Value * 100)
		end)
		row.Visible = true
		row.Parent = soundList
	end
end

-- Controls: a row per action in MenuSettings, copied from the hidden Row.
-- Click its button, then press a key, mouse button or controller button.
-- Rebinds are SaveService settings, so a save slot keeps them.
local controlsList = pages.Controls.List
local actionRow = controlsList:WaitForChild("Row")
local waiting = nil

local function showBinding(row)
	row.Binding.Text = table.concat(InputService:GetActionInputs(row.Name), ", ")
	row.Binding.Class = "gm-binding"
end

for _, action in settings.Actions do
	local row = actionRow:Clone()
	row.Name = action
	row.Label.Text = action
	row.Visible = true
	row.Parent = controlsList
	showBinding(row)
	row.Binding.Activated:Connect(function()
		if waiting then
			showBinding(waiting)
		end
		waiting = row
		row.Binding.Text = "Press a key..."
		row.Binding.Class = "gm-binding gm-listening"
	end)
end

-- The VR page is only for someone playing in a headset. (Asked each time
-- the menu opens: the headset can start after this script does.)
local function pageOffered(name: string): boolean
	return on(name .. "Page") and (name ~= "VR" or UserGameSettings.XRActive)
end

-- The tabs down the Settings card pick its page.
local function showPage(name: string)
	pages.CurrentPage = name
	for _, tab in tabs:GetChildren() do
		tab.Class = if tab.Name == name then "gm-tab gm-tab-on" else "gm-tab"
	end
	refreshAll()
end

for _, tab in tabs:GetChildren() do
	tab.Activated:Connect(function()
		showPage(tab.Name)
	end)
	-- Pages that are switched off lose their tab too.
	tab.Visible = pageOffered(tab.Name)
end

-- Players: everyone in the game, you first.
local playerList = playersCard:WaitForChild("List")
local playerRow = playerList:WaitForChild("PlayerRow")

local function showPlayers()
	for _, row in playerList:GetChildren() do
		if row ~= playerRow then
			row:Destroy()
		end
	end
	local everyone = Players:GetPlayers()
	table.sort(everyone, function(a, b)
		if a == Players.LocalPlayer or b == Players.LocalPlayer then
			return a == Players.LocalPlayer
		end
		return a.Name < b.Name
	end)
	for _, player in everyone do
		local row = playerRow:Clone()
		row.Name = player.Name
		row.PlayerName.Text = player.Name
		row.Initial.Text = string.upper(string.sub(player.Name, 1, 1))
		row.Tag.Text = if player == Players.LocalPlayer then "You" else ""
		row.Visible = true
		row.Parent = playerList
	end
	local count = #everyone
	playersCard.Count.Text = count .. (if count == 1 then " player" else " players") .. " in this game"
end

-- Multiplayer: your name, hosting, joining by address, link or code, and
-- games on the local network, all through NetworkService.
local showMultiplayer = function() end
local multiplayerOpen = function(): boolean
	return false
end
if multiplayerCard then
	local list = multiplayerCard:WaitForChild("List")
	local status = multiplayerCard:WaitForChild("Status")
	local nameRow = list:WaitForChild("YourName")
	local hostRow = list:WaitForChild("Host")
	local hostingRow = list:WaitForChild("Hosting")
	local joinRow = list:WaitForChild("Join")
	local connectedRow = list:WaitForChild("Connected")
	local lanRow = list:WaitForChild("Lan")
	local lanGame = list:WaitForChild("LanGame")

	local function trimmed(text: string): string
		return (string.gsub(text, "^%s*(.-)%s*$", "%1"))
	end

	-- The name goes with the player when they host or join (it's their
	-- DisplayName there too): the host makes it unique ("Player2") if
	-- someone has it already.
	local function useName()
		local name = trimmed(nameRow.Control.Text)
		local me = Players.LocalPlayer
		if name ~= "" and me and me.Name ~= name then
			me.Name = name
		end
	end

	local function joinInfoText(): string
		local info = NetworkService:GetJoinInfo()
		local ways = {}
		if info.Code then
			table.insert(ways, "code " .. info.Code)
		end
		if info.PublicAddress then
			table.insert(ways, "over the internet " .. info.PublicAddress)
		end
		if info.Address then
			table.insert(ways, "on this network " .. info.Address)
		end
		return table.concat(ways, ", ")
	end

	-- Shows the rows for what this device is doing: playing alone,
	-- hosting or joined.
	local function refresh()
		local hosting = NetworkService.IsHost
		local joined = NetworkService.IsConnected and not hosting
		hostRow.Visible = not NetworkService.IsConnected
		joinRow.Visible = not NetworkService.IsConnected
		nameRow.Visible = not NetworkService.IsConnected
		lanRow.Visible = not NetworkService.IsConnected
		hostingRow.Visible = hosting
		connectedRow.Visible = joined
		if hosting then
			local info = NetworkService:GetJoinInfo()
			hostingRow.Info.Text = info.Link or info.Code or info.PublicAddress or info.Address or ""
			hostingRow.Hint.Text = joinInfoText()
		end
		if joined then
			local count = #Players:GetPlayers()
			connectedRow.Hint.Text = count .. (if count == 1 then " player" else " players") .. " in this game"
		end
		if NetworkService.IsConnected then
			for _, row in list:GetChildren() do
				if row.Name == "Found" then
					row:Destroy()
				end
			end
		end
	end

	showMultiplayer = function()
		if nameRow.Control.Text == "" and Players.LocalPlayer then
			nameRow.Control.Text = Players.LocalPlayer.Name
		end
		refresh()
	end
	multiplayerOpen = function(): boolean
		return multiplayerCard.Visible
	end

	hostRow.Start.Activated:Connect(function()
		local portText = trimmed(hostRow.Port.Text)
		local port = tonumber(portText)
		if portText ~= "" and (port == nil or port < 1 or port > 65535 or port % 1 ~= 0) then
			status.Text = "The port is a whole number from 1 to 65535."
			return
		end
		useName()
		status.Text = "Starting to host..."
		NetworkService:Host(port, trimmed(hostRow.Password.Text))
	end)

	local function join(address: string, password: string)
		if address == "" then
			status.Text = "Type the host's address, join link or code first."
			return
		end
		useName()
		status.Text = "Joining " .. address .. "..."
		NetworkService:Join(address, password)
	end

	joinRow.Start.Activated:Connect(function()
		join(trimmed(joinRow.Address.Text), trimmed(joinRow.Password.Text))
	end)

	hostingRow.Stop.Activated:Connect(function()
		NetworkService:Disconnect()
		status.Text = "Stopped hosting."
	end)

	connectedRow.Leave.Activated:Connect(function()
		NetworkService:Disconnect()
		status.Text = "Left the game."
	end)

	-- Each game that answers gets a copy of LanGame, named "Found".
	lanRow.Find.Activated:Connect(function()
		for _, row in list:GetChildren() do
			if row.Name == "Found" then
				row:Destroy()
			end
		end
		lanRow.Find.Interactable = false
		status.Text = "Looking for games on your network..."
		local games = NetworkService:FindLanGames()
		lanRow.Find.Interactable = true
		status.Text = if #games == 0
			then "No games answered on your network."
			else #games .. (if #games == 1 then " game" else " games") .. " on your network."
		for _, found in games do
			local row = lanGame:Clone()
			row.Name = "Found"
			row.Label.Text = found.Name
			row.Hint.Text = string.format(
				"%s, %d of %d players%s",
				found.Address,
				found.Players,
				found.MaxPlayers,
				if found.HasPassword then ", needs a password" else ""
			)
			row.Visible = true
			row.Parent = list
			row.Join.Activated:Connect(function()
				join(found.Address, trimmed(joinRow.Password.Text))
			end)
		end
	end)

	NetworkService.ConnectionFailed:Connect(function(reason)
		status.Text = reason
		refresh()
	end)
	NetworkService.JoinInfoChanged:Connect(function()
		if NetworkService.IsHost then
			status.Text = "Hosting. Other players join with what's shown below."
		end
		refresh()
	end)
	Players.PlayerAdded:Connect(refresh)
	Players.PlayerRemoving:Connect(function()
		task.defer(refresh)
	end)
	-- Hosting and joining take effect a frame after they're asked for.
	local wasConnected = NetworkService.IsConnected
	game:GetService("RunService").Heartbeat:Connect(function()
		if NetworkService.IsConnected ~= wasConnected then
			wasConnected = NetworkService.IsConnected
			if not wasConnected and status.Text ~= "Stopped hosting." and status.Text ~= "Left the game." then
				status.Text = ""
			end
			refresh()
		end
	end)
	if NetworkService.IsConnected then
		status.Text = if NetworkService.IsHost then "Hosting." else "Joined."
	end
end

-- Which card is open beside the rail: "Settings", "Players",
-- "Multiplayer" or nil.
local CARDS = { "Settings", "Players", "Multiplayer" }
local function showCard(name: string?)
	settingsCard.Visible = name == "Settings"
	playersCard.Visible = name == "Players"
	if multiplayerCard then
		multiplayerCard.Visible = name == "Multiplayer"
	end
	for _, card in CARDS do
		local button = buttons:FindFirstChild(card)
		if button then
			button.Class = if card == name then "gm-button gm-current" else "gm-button"
		end
	end
	if name == "Settings" then
		local page = pages.CurrentPage ~= "" and pages.CurrentPage or "Graphics"
		showPage(if pageOffered(page) then page else "Graphics")
	elseif name == "Players" then
		showPlayers()
	elseif name == "Multiplayer" then
		showMultiplayer()
	end
end

local function isOpen(): boolean
	return pause.Visible
end

local function setOpen(open: boolean)
	backdrop.Visible = open
	pause.Visible = open
	menuButton.Visible = not open and on("MenuButton")
	confirm.Visible = false
	showCard(nil)
	if waiting then
		showBinding(waiting)
		waiting = nil
	end
	-- Frees the cursor, holds the character still and hides the hotbar,
	-- chat and leaderboard while the menu is open.
	GuiService.MenuIsOpen = open
	if open then
		local vrTab = tabs:FindFirstChild("VR")
		if vrTab then
			vrTab.Visible = pageOffered("VR")
		end
		pause.Status.Text = ""
		-- Save and Load need GameSaves.server.lua's SaveGame.
		local saves = SharedStorage:FindFirstChild("SaveGame") ~= nil
		buttons.Save.Visible = on("SaveAndLoad") and saves
		buttons.Load.Visible = on("SaveAndLoad") and saves
	end
end

pause.Title.Text = settings.Title or "Game menu"
buttons.Settings.Visible = on("SettingsButton")
buttons.Players.Visible = on("PlayersButton")
-- Multiplayer is for games made to be played together: off unless
-- MenuSettings turns it on.
local multiplayerButton = buttons:FindFirstChild("Multiplayer")
if multiplayerButton then
	multiplayerButton.Visible = multiplayerCard ~= nil and settings.Multiplayer == true
end
buttons.Reset.Visible = on("ResetCharacter")
pause.Leave.Visible = on("LeaveButton")

menuButton.Visible = on("MenuButton")
-- A cutscene (a Sequence that locks the player's input) keeps the button
-- out of the shot, as the engine keeps its own overlays out.
local hiddenForCutscene = false
game:GetService("RunService").BeforeRender:Connect(function()
	local cutscene = GuiService.CutsceneIsPlaying
	if cutscene ~= hiddenForCutscene then
		hiddenForCutscene = cutscene
		menuButton.Visible = not cutscene and not isOpen() and on("MenuButton")
	end
end)
menuButton.Activated:Connect(function()
	setOpen(true)
end)

buttons.Resume.Activated:Connect(function()
	setOpen(false)
end)

buttons.Settings.Activated:Connect(function()
	showCard(if settingsCard.Visible then nil else "Settings")
end)

buttons.Players.Activated:Connect(function()
	showCard(if playersCard.Visible then nil else "Players")
end)

if multiplayerButton and multiplayerCard then
	multiplayerButton.Activated:Connect(function()
		showCard(if multiplayerCard.Visible then nil else "Multiplayer")
	end)
end

for _, card in { settingsCard, playersCard, multiplayerCard } do
	card.Close.Activated:Connect(function()
		showCard(nil)
	end)
end

for _, action in { "Save", "Load" } do
	buttons[action].Activated:Connect(function()
		local saveGame = SharedStorage:FindFirstChild("SaveGame")
		if saveGame then
			pause.Status.Text = saveGame:InvokeServer(action)
		end
	end)
end

-- Reset character asks GameMenu.server.lua for a new character.
buttons.Reset.Activated:Connect(function()
	local reset = SharedStorage:FindFirstChild("ResetCharacter")
	if reset then
		reset:FireServer()
		setOpen(false)
	end
end)

pause.Leave.Activated:Connect(function()
	confirm.Visible = true
end)

-- On a touch screen the Controls page has a row that opens the touch
-- controls' edit mode, where the player moves, sizes and hides them.
local touchRow = actionRow:Clone()
touchRow.Name = "TouchControls"
touchRow.Label.Text = "Touch controls"
touchRow.Binding.Text = "Edit layout"
touchRow.Parent = controlsList
touchRow.Binding.Activated:Connect(function()
	setOpen(false)
	GuiService:EditTouchControls()
end)
local function showTouchRow()
	touchRow.Visible = InputService.TouchEnabled and GuiService.TouchControlsEnabled
end
showTouchRow()
-- Asked each time the menu opens: a computer's touch screen can be used
-- after this script starts.
pause:GetPropertyChangedSignal("Visible"):Connect(showTouchRow)

confirm.Cancel.Activated:Connect(function()
	confirm.Visible = false
end)

confirm.Leave.Activated:Connect(function()
	GuiService:LeaveGame()
end)

Players.PlayerAdded:Connect(function()
	if playersCard.Visible then
		showPlayers()
	end
end)

Players.PlayerRemoving:Connect(function()
	if playersCard.Visible then
		task.defer(showPlayers)
	end
end)

local MOUSE_BUTTONS = {
	[Enum.UserInputType.MouseButton1] = true,
	[Enum.UserInputType.MouseButton2] = true,
	[Enum.UserInputType.MouseButton3] = true,
}

-- Whether `input` is one of the Menu action's keys or buttons (with the
-- player's rebinds).
local function isMenuInput(input): boolean
	for _, name in InputService:GetActionInputs("Menu") do
		if input.KeyCode.Name == name then
			return true
		end
	end
	return false
end

InputService.InputBegan:Connect(function(input, gameProcessedEvent)
	if waiting then
		local new = nil
		if input.KeyCode == Enum.KeyCode.Escape then
			-- Escape gives up waiting and keeps the old binding.
			showBinding(waiting)
			waiting = nil
			return
		elseif input.KeyCode ~= Enum.KeyCode.Unknown then
			new = input.KeyCode
		elseif MOUSE_BUTTONS[input.UserInputType] and not gameProcessedEvent then
			new = input.UserInputType
		end
		if new then
			InputService:RebindAction(waiting.Name, { new })
			showBinding(waiting)
			waiting = nil
		end
		return
	end
	-- While the menu is open every input reaches scripts as processed (it's
	-- the menu's), so only a closed menu checks gameProcessedEvent.
	if not isMenuInput(input) or (gameProcessedEvent and not isOpen()) then
		return
	end
	if confirm.Visible then
		confirm.Visible = false
	elseif settingsCard.Visible or playersCard.Visible or multiplayerOpen() then
		showCard(nil)
	else
		setOpen(not isOpen())
	end
end)
