-- Game tests for the gameplay foundations (feature expansion AE-01.1):
-- run them from the editor's Tests panel, or with
-- `cargo run -p axcenity-testing -- crates/samples/projects/gameplay-foundations`.
local Gameplay = game:GetService("GameplayService")
local Factions = game:GetService("FactionService")

describe("Smite (an ability from a data table)", function()
	local hero, smite, bandit, guard

	beforeEach(function()
		hero = Test.find("Workspace.Hero")
		smite = Test.find("Workspace.Hero.Smite")
		bandit = Test.find("Workspace.Bandit.Health")
		guard = Test.find("Workspace.Guard.Health")
	end)

	it("needs Level 2, as its Requires condition says", function()
		Test.press("Smite")
		Test.step()
		expect(bandit.Health).toBe(100)
		local ok, why = smite:CanActivate()
		expect(ok).toBe(false)
		expect(string.find(why, "Level", 1, true) ~= nil).toBe(true)
	end)

	it("hits only the factions the hero's is hostile to", function()
		hero:SetAttribute("Level", 2)
		Test.press("Smite")
		Test.step()
		expect(hero).toHaveAttribute("Mana", 40)
		expect(bandit.Health).toBe(90)
		expect(guard.Health).toBe(100)
	end)

	it("hits no one after a truce", function()
		hero:SetAttribute("Level", 2)
		Factions:SetRelation("Town", "Bandits", "Neutral")
		Test.press("Smite")
		Test.step()
		expect(bandit.Health).toBe(100)
	end)

	it("can't be cast while frozen: Status.Cold.Frozen is under Status", function()
		hero:SetAttribute("Level", 2)
		hero:ApplyEffect(game.SharedStorage.Effects.Frost)
		Test.step()
		expect(hero:HasTagUnder("Status")).toBe(true)
		expect((smite:CanActivate())).toBe(false)
		Test.step(2.2)
		expect(hero:HasTagUnder("Status")).toBe(false)
		expect((smite:CanActivate())).toBe(true)
	end)
end)

describe("Strength (a stat)", function()
	local hero, effects

	beforeEach(function()
		hero = Test.find("Workspace.Hero")
		effects = game.SharedStorage.Effects
	end)

	it("adds before it multiplies, whatever the order, and comes back exactly", function()
		local rage = hero:ApplyEffect(effects.Rage)
		hero:ApplyEffect(effects.Blessing)
		Test.step()
		expect(hero).toHaveAttribute("Strength", 30)
		expect(hero:GetStatBase("Strength")).toBe(10)
		rage:Destroy()
		Test.step()
		expect(hero).toHaveAttribute("Strength", 15)
	end)

	it("keeps only the strongest blessing", function()
		local great = effects.Blessing:Clone()
		great.Amount = 12
		hero:ApplyEffect(effects.Blessing)
		hero:ApplyEffect(great)
		Test.step()
		expect(hero).toHaveAttribute("Strength", 22)
	end)

	it("loses the shrine's blessing when the shrine takes it back", function()
		local shrine = Test.find("Workspace.Shrine")
		hero:ApplyEffect(effects.Blessing, shrine)
		Test.step()
		expect(hero).toHaveAttribute("Strength", 15)
		expect(hero:RemoveEffectsFrom(shrine)).toBe(1)
		Test.step()
		expect(hero).toHaveAttribute("Strength", 10)
		expect(hero).never.toHaveAttribute("StrengthBase")
	end)
end)

describe("GameplayService:Check", function()
	it("reads relations between two Models", function()
		local hero = Test.find("Workspace.Hero")
		local hostile = { relation = "Hostile" }
		expect(Gameplay:Check(hostile, hero, Test.find("Workspace.Bandit"))).toBe(true)
		local ok, why = Gameplay:Check(hostile, hero, Test.find("Workspace.Guard"))
		expect(ok).toBe(false)
		expect(why).toBeTruthy()
	end)
end)
