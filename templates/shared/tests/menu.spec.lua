-- Game tests for the game menu. Run them from the editor's Tests panel
-- (View > Panels > Tests), or with
-- `cargo run -p axcenity-testing -- <this project's folder>`.
describe("Game menu", function()
	local menu
	local GuiService = game:GetService("GuiService")

	beforeEach(function()
		menu = Test.find("Workspace.GameMenu")
		Test.step()
	end)

	afterEach(function()
		if menu.Pause.Visible then
			Test.click(menu.Pause.Buttons.Resume)
		end
	end)

	it("opens on Menu and closes on Resume", function()
		expect(menu.Pause.Visible).toBe(false)
		Test.press("Menu")
		expect(menu.Pause.Visible).toBe(true)
		expect(menu.Backdrop.Visible).toBe(true)
		Test.click(menu.Pause.Buttons.Resume)
		expect(menu.Pause.Visible).toBe(false)
		expect(menu.Backdrop.Visible).toBe(false)
	end)

	it("opens from the Menu button, which hides while it's open", function()
		expect(menu.MenuButton.Visible).toBe(true)
		Test.click(menu.MenuButton)
		expect(menu.Pause.Visible).toBe(true)
		expect(menu.MenuButton.Visible).toBe(false)
		Test.click(menu.Pause.Buttons.Resume)
		expect(menu.MenuButton.Visible).toBe(true)
	end)

	it("holds the character still while it's open", function()
		Test.press("Menu")
		local character = game.Players:GetPlayers()[1].Character
		local body = character:FindFirstChildWhichIsA("BasePart", true)
		local start = body.Position
		Test.press("W", 0.5)
		expect((body.Position - start).Magnitude).toBeLessThan(0.1)
	end)

	it("closes a card first, then the menu, on Menu", function()
		Test.press("Menu")
		Test.click(menu.Pause.Buttons.Settings)
		expect(menu.Settings.Visible).toBe(true)
		Test.press("Menu")
		expect(menu.Settings.Visible).toBe(false)
		expect(menu.Pause.Visible).toBe(true)
		Test.press("Menu")
		expect(menu.Pause.Visible).toBe(false)
	end)

	it("lists the graphics presets", function()
		Test.press("Menu")
		Test.click(menu.Pause.Buttons.Settings)
		expect(menu.Settings.Pages.CurrentPage).toBe("Graphics")
		local quality = menu.Settings.Pages.Graphics.List.GraphicsQuality.Control
		expect(quality.Options).toBe("Automatic\nLow\nMedium\nHigh\nUltra")
		expect(quality.Value ~= "").toBe(true)
		-- The display mode is the built game's: the editor's Play button
		-- picks its window, so the row hides there.
		local display = menu.Settings.Pages.Graphics.List.DisplayMode
		expect(display.Control.Options).toBe("Windowed\nFullscreen\nBorderless")
		expect(display.Visible).toBe(false)
	end)

	it("changes the text size and turns the chat off and on", function()
		Test.press("Menu")
		Test.click(menu.Pause.Buttons.Settings)
		Test.click(menu.Settings.Tabs.Interface)
		expect(menu.Settings.Pages.CurrentPage).toBe("Interface")
		local textSize = menu.Settings.Pages.Interface.List.TextScale.Control
		textSize.Value = 150
		Test.step()
		expect(GuiService.TextScale).toBeNear(1.5)
		textSize.Value = 100
		Test.click(menu.Settings.Tabs.Chat)
		local chat = menu.Settings.Pages.Chat.List.ChatEnabled.Control
		expect(chat.Value).toBe(true)
		chat.Value = false
		Test.step()
		expect(game:GetService("TextChatService").ChatEnabled).toBe(false)
		chat.Value = true
		Test.step()
		expect(game:GetService("TextChatService").ChatEnabled).toBe(true)
	end)

	it("rebinds Jump on the Controls page", function()
		Test.press("Menu")
		Test.click(menu.Pause.Buttons.Settings)
		Test.click(menu.Settings.Tabs.Controls)
		local jump = menu.Settings.Pages.Controls.List.Jump
		Test.click(jump.Binding)
		expect(jump.Binding.Text).toBe("Press a key...")
		Test.press("K")
		expect(jump.Binding.Text).toBe("K")
	end)

	it("lists the players", function()
		Test.press("Menu")
		Test.click(menu.Pause.Buttons.Players)
		local me = game.Players:GetPlayers()[1]
		local row = menu.Players.List:FindFirstChild(me.Name)
		expect(row).toBeTruthy()
		expect(row.Tag.Text).toBe("You")
	end)

	it("asks before leaving", function()
		Test.press("Menu")
		Test.click(menu.Pause.Leave)
		expect(menu.Confirm.Visible).toBe(true)
		Test.click(menu.Confirm.Cancel)
		expect(menu.Confirm.Visible).toBe(false)
		expect(menu.Pause.Visible).toBe(true)
	end)

	it("saves to the slot and loads it back", function()
		Test.press("Menu")
		Test.click(menu.Pause.Buttons.Save)
		Test.wait(function()
			return menu.Pause.Status.Text == "Saved to slot 1"
		end)
		local probe = Instance.new("Part")
		probe.Name = "MadeAfterSaving"
		probe.Anchored = true
		probe.Parent = workspace
		Test.click(menu.Pause.Buttons.Load)
		Test.wait(function()
			return menu.Pause.Status.Text == "Loaded slot 1"
		end)
		expect(workspace:FindFirstChild("MadeAfterSaving")).toBe(nil)
	end)
end)
